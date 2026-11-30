//! Request-level middleware, ported from `backend/main.py`:
//! security headers, JSON request logging and the trusted-host check.
//! CORS and gzip are configured in `main.rs` (`actix_cors`, `middleware::Compress`).
//!
//! The per-request transaction is `transaction` below (commit below 400, rollback otherwise).
//! See `TODO.md`, Phase 21.

use std::time::Instant;

use actix_web::HttpMessage;
use actix_web::body::{EitherBody, MessageBody};
use actix_web::dev::{ServiceRequest, ServiceResponse};
use actix_web::http::header::{HeaderName, HeaderValue};
use actix_web::middleware::Next;
use actix_web::{Error, HttpResponse, web};

use crate::error::ApiError;
use crate::state::AppState;

const SECURITY_HEADERS: &[(&str, &str)] = &[
    ("x-content-type-options", "nosniff"),
    ("x-frame-options", "DENY"),
    ("x-xss-protection", "1; mode=block"),
    (
        "strict-transport-security",
        "max-age=31536000; includeSubDomains",
    ),
    ("content-security-policy", "default-src 'self'"),
    ("referrer-policy", "strict-origin-when-cross-origin"),
];

pub async fn security_headers(
    req: ServiceRequest,
    next: Next<impl MessageBody>,
) -> Result<ServiceResponse<impl MessageBody>, Error> {
    let mut res = next.call(req).await?;
    let headers = res.headers_mut();
    for (name, value) in SECURITY_HEADERS {
        headers.insert(
            HeaderName::from_static(name),
            HeaderValue::from_static(value),
        );
    }
    Ok(res)
}

pub async fn request_logging(
    req: ServiceRequest,
    next: Next<impl MessageBody>,
) -> Result<ServiceResponse<impl MessageBody>, Error> {
    let started = Instant::now();
    let method = req.method().to_string();
    let path = req.path().to_string();
    let client_ip = crate::client_ip::client_ip(req.request())
        .map(|ip| ip.to_string())
        .unwrap_or_else(|| "unknown".to_string());
    let user_agent = req
        .headers()
        .get("user-agent")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("unknown")
        .to_string();

    // Handler errors arrive as `Err` (they are only turned into responses further out), so log
    // both arms: otherwise every 4xx/5xx would be missing from the request log.
    let result = next.call(req).await;
    let status = match &result {
        Ok(res) => res.status().as_u16(),
        Err(err) => err.as_response_error().status_code().as_u16(),
    };

    let entry = serde_json::json!({
        "method": method,
        "path": path,
        "status_code": status,
        "process_time_ms": format!("{:.2}", started.elapsed().as_secs_f64() * 1000.0),
        "client_ip": client_ip,
        "user_agent": user_agent,
    });
    tracing::info!("{entry}");
    result
}

/// Rejects requests whose `Host` header is not in `ALLOWED_HOSTS` (Starlette's
/// `TrustedHostMiddleware` behaviour: plain-text 400). `*.example.com` wildcards are supported.
pub async fn trusted_host<B: MessageBody + 'static>(
    req: ServiceRequest,
    next: Next<B>,
) -> Result<ServiceResponse<EitherBody<B>>, Error> {
    let allowed = req
        .app_data::<web::Data<AppState>>()
        .map(|state| state.config.allowed_hosts.clone())
        .unwrap_or_default();

    // The raw Host header. `connection_info()` would take X-Forwarded-Host from any client.
    let host = req
        .headers()
        .get(actix_web::http::header::HOST)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    let hostname = strip_port(&host);

    if !host_allowed(hostname, &allowed) {
        let res = HttpResponse::BadRequest()
            .content_type("text/plain; charset=utf-8")
            .body("Invalid host header");
        return Ok(req.into_response(res).map_into_right_body());
    }

    let res = next.call(req).await?;
    Ok(res.map_into_left_body())
}

fn strip_port(host: &str) -> &str {
    // Bracketed IPv6 literal: `[::1]:8000` -> `[::1]`.
    if let Some(rest) = host.strip_prefix('[') {
        return rest
            .split(']')
            .next()
            .map(|h| &host[..h.len() + 2])
            .unwrap_or(host);
    }
    match host.rsplit_once(':') {
        Some((name, port)) if port.chars().all(|c| c.is_ascii_digit()) => name,
        _ => host,
    }
}

fn host_allowed(hostname: &str, allowed: &[String]) -> bool {
    allowed.iter().any(|pattern| {
        if pattern == "*" {
            return true;
        }
        if let Some(suffix) = pattern.strip_prefix("*.") {
            return hostname.len() > suffix.len() + 1 && hostname.ends_with(&format!(".{suffix}"));
        }
        pattern.eq_ignore_ascii_case(hostname)
    })
}

/// Runs the request inside one transaction: commit when the response is below 400, roll back
/// otherwise (Python `TransactionMiddleware`). A handler error or a failed commit yields a 500.
pub async fn transaction(
    req: ServiceRequest,
    next: Next<impl MessageBody>,
) -> Result<ServiceResponse<impl MessageBody>, Error> {
    if crate::tx::bypasses_transaction(req.path()) {
        return next.call(req).await;
    }
    let Some(state) = req.app_data::<web::Data<AppState>>().cloned() else {
        return next.call(req).await;
    };
    let tx = state
        .pool
        .begin()
        .await
        .map_err(|e| ApiError::internal(format!("could not start transaction: {e}")))?;
    let db = crate::tx::Db::new(tx);
    req.extensions_mut().insert(db.clone());

    let result = next.call(req).await;
    let succeeded = match &result {
        Ok(res) => res.status().as_u16() < 400,
        Err(err) => err.as_response_error().status_code().as_u16() < 400,
    };
    match db.finish(succeeded).await {
        Ok(()) => result,
        Err(e) => Err(ApiError::internal(format!("transaction finish failed: {e}")).into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_ports_and_ipv6() {
        assert_eq!(strip_port("localhost:8000"), "localhost");
        assert_eq!(strip_port("127.0.0.1"), "127.0.0.1");
        assert_eq!(strip_port("[::1]:8000"), "[::1]");
    }

    #[test]
    fn matches_exact_and_wildcard_hosts() {
        let allowed = vec!["localhost".to_string(), "*.tpt.example".to_string()];
        assert!(host_allowed("localhost", &allowed));
        assert!(host_allowed("api.tpt.example", &allowed));
        assert!(!host_allowed("tpt.example", &allowed));
        assert!(!host_allowed("evil.com", &allowed));
    }
}
