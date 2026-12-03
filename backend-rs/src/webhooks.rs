//! Outbound webhooks. An organisation subscribes a https URL to some events. When an event happens,
//! the server posts a JSON body to each subscriber after the change commits, signed with
//! HMAC-SHA256 so the receiver can check it. Delivery is best effort: a failed post is logged, not
//! retried, and it never fails the request that caused it.

use std::process::Stdio;
use std::sync::OnceLock;

use aes_gcm::aead::Aead;
use aes_gcm::{Aes256Gcm, KeyInit, Nonce};

use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::AssertSqlSafe;
use tokio::io::AsyncWriteExt;
use uuid::Uuid;

use crate::error::{ApiError, ApiResult};
use crate::tx::Db;

/// The events a subscription may name.
pub const EVENTS: &[&str] = &[
    "project.created",
    "project.updated",
    "report.status_changed",
    "sensor.threshold",
];

/// The key that seals signing secrets at rest. It is derived from `SECRET_KEY` at startup.
static SEAL_KEY: OnceLock<[u8; 32]> = OnceLock::new();

/// Sets the sealing key from the server's `SECRET_KEY`. Called once at startup.
pub fn init_seal_key(secret_key: &str) {
    let key: [u8; 32] =
        Sha256::digest(format!("tpt-webhook-secrets:{secret_key}").as_bytes()).into();
    let _ = SEAL_KEY.set(key);
}

fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn from_hex(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(text.get(i..i + 2)?, 16).ok())
        .collect()
}

/// A 96-bit GCM nonce from raw bytes. Fails if the length is wrong.
fn nonce_from(bytes: &[u8]) -> Result<Nonce<aes_gcm::aead::consts::U12>, String> {
    Nonce::try_from(bytes).map_err(|_| "nonce has the wrong length".to_string())
}

fn cipher() -> Result<Aes256Gcm, String> {
    let key = SEAL_KEY
        .get()
        .ok_or_else(|| "webhook encryption key is not set".to_string())?;
    Aes256Gcm::new_from_slice(key).map_err(|e| e.to_string())
}

/// Seals a signing secret with AES-256-GCM under a fresh random nonce. The result is the nonce and
/// the ciphertext, hex-encoded. Only the sealed form is stored.
pub fn seal(secret: &str) -> Result<String, String> {
    let nonce_bytes: [u8; 12] = Uuid::new_v4().as_bytes()[..12]
        .try_into()
        .map_err(|_| "nonce".to_string())?;
    let ciphertext = cipher()?
        .encrypt(&nonce_from(&nonce_bytes)?, secret.as_bytes())
        .map_err(|_| "could not seal the webhook secret".to_string())?;
    Ok(format!("{}{}", to_hex(&nonce_bytes), to_hex(&ciphertext)))
}

/// Opens a sealed secret. Fails if the data was altered or the key is different.
pub fn open(sealed: &str) -> Result<String, String> {
    let bytes = from_hex(sealed).ok_or_else(|| "sealed secret is malformed".to_string())?;
    if bytes.len() < 12 {
        return Err("sealed secret is malformed".to_string());
    }
    let (nonce, ciphertext) = bytes.split_at(12);
    let plain = cipher()?
        .decrypt(&nonce_from(nonce)?, ciphertext)
        .map_err(|_| "sealed secret could not be opened".to_string())?;
    String::from_utf8(plain).map_err(|_| "sealed secret is not text".to_string())
}

/// Largest body a subscriber is sent. Anything bigger is not sent.
const MAX_BODY_BYTES: usize = 64 * 1024;

/// HMAC-SHA256 of `message` with `key`, hex-encoded (RFC 2104).
pub fn hmac_sha256_hex(key: &[u8], message: &[u8]) -> String {
    const BLOCK: usize = 64;
    let mut k = if key.len() > BLOCK {
        Sha256::digest(key).to_vec()
    } else {
        key.to_vec()
    };
    k.resize(BLOCK, 0);
    let ipad: Vec<u8> = k.iter().map(|b| b ^ 0x36).collect();
    let opad: Vec<u8> = k.iter().map(|b| b ^ 0x5c).collect();
    let mut inner = Sha256::new();
    inner.update(&ipad);
    inner.update(message);
    let inner_hash = inner.finalize();
    let mut outer = Sha256::new();
    outer.update(&opad);
    outer.update(inner_hash);
    outer
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// A subscriber URL must be https, name a public host, and fit in the column.
pub fn validate_url(url: &str) -> ApiResult<()> {
    let lower = url.to_ascii_lowercase();
    let Some(rest) = lower.strip_prefix("https://") else {
        return Err(ApiError::validation("url", "must start with https://"));
    };
    if url.len() > 500 {
        return Err(ApiError::validation(
            "url",
            "is too long (500 characters at most)",
        ));
    }
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = authority.rsplit_once('@').map_or(authority, |(_, h)| h);
    let host = if let Some(stripped) = host.strip_prefix('[') {
        stripped.split(']').next().unwrap_or("")
    } else {
        host.split(':').next().unwrap_or("")
    };
    let private = host.is_empty()
        || host == "localhost"
        || host.ends_with(".localhost")
        || host.ends_with(".local")
        || host.starts_with("127.")
        || host.starts_with("10.")
        || host.starts_with("192.168.")
        || host.starts_with("169.254.")
        || host == "0.0.0.0"
        || host == "::1"
        || (host.contains(':')
            && (host.starts_with("fc") || host.starts_with("fd") || host.starts_with("fe80")))
        || host
            .strip_prefix("172.")
            .and_then(|r| r.split('.').next())
            .and_then(|o| o.parse::<u8>().ok())
            .is_some_and(|o| (16..=31).contains(&o));
    if private {
        return Err(ApiError::validation(
            "url",
            "must name a public host (not localhost or a private address)",
        ));
    }
    Ok(())
}

/// Records an event for the organisation's subscribers. The posts happen only after the request
/// commits, so a subscriber never hears about a change that was rolled back.
pub async fn emit(
    db: &Db,
    organisation_id: Option<Uuid>,
    event: &str,
    data: Value,
) -> ApiResult<()> {
    let rows: Vec<(String, String, Option<String>)> = sqlx::query_as(AssertSqlSafe(
        "SELECT url, secret, secret_enc FROM webhooks WHERE organisation_id IS NOT DISTINCT FROM $1          AND revoked_at IS NULL AND $2 = ANY(events)",
    ))
    .bind(organisation_id)
    .bind(event)
    .fetch_all(&mut **db.conn().await)
    .await?;
    // Sealed secrets are opened here. A subscription that cannot be opened is skipped, never sent
    // unsigned. Rows from before sealing hold the secret in plain text and still work.
    let subscribers: Vec<(String, String)> = rows
        .into_iter()
        .filter_map(|(url, plain, sealed)| match sealed {
            Some(sealed) => match open(&sealed) {
                Ok(secret) => Some((url, secret)),
                Err(e) => {
                    tracing::warn!(error = %e, "skipping a webhook whose secret cannot be opened");
                    None
                }
            },
            None => Some((url, plain)),
        })
        .collect();
    if subscribers.is_empty() {
        return Ok(());
    }
    let body = json!({
        "event": event,
        "occurred_at": chrono::Utc::now().to_rfc3339(),
        "data": data,
    });
    let text = body.to_string();
    db.on_commit(move || {
        for (url, secret) in subscribers {
            let text = text.clone();
            actix_web::rt::spawn(async move {
                if let Err(e) = deliver(&url, &secret, &text).await {
                    tracing::warn!(error = %e, "webhook delivery failed");
                }
            });
        }
    });
    Ok(())
}

/// Posts one signed body to one subscriber, through curl. The body goes in on stdin, and the
/// signing secret never leaves this process: only its HMAC is sent.
async fn deliver(url: &str, secret: &str, body: &str) -> Result<(), String> {
    if body.len() > MAX_BODY_BYTES {
        return Err("body is too large to send".to_string());
    }
    if !url.starts_with("https://") {
        return Err("subscriber URL is not https".to_string());
    }
    let signature = format!(
        "sha256={}",
        hmac_sha256_hex(secret.as_bytes(), body.as_bytes())
    );
    // Up to three attempts, with a pause before each retry. A receiver that is down for longer than
    // that misses the event; the event itself is still in the audit trail.
    let mut last_error = String::new();
    for (attempt, pause) in [(1, 0u64), (2, 2), (3, 8)] {
        if pause > 0 {
            tokio::time::sleep(std::time::Duration::from_secs(pause)).await;
        }
        match post_once(url, &signature, body).await {
            Ok(()) => return Ok(()),
            Err(e) => last_error = format!("attempt {attempt}: {e}"),
        }
    }
    Err(last_error)
}

/// One POST to a subscriber, with the signature header and the body on stdin.
async fn post_once(url: &str, signature: &str, body: &str) -> Result<(), String> {
    let mut child = tokio::process::Command::new("curl")
        .args([
            "-sS",
            "-m",
            "10",
            "--max-redirs",
            "0",
            "--proto",
            "=https",
            "-X",
            "POST",
            "-H",
            "Content-Type: application/json",
            "-H",
        ])
        .arg(format!("X-Tpt-Signature: {signature}"))
        .args(["--data-binary", "@-", url])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("could not start curl: {e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(body.as_bytes())
            .await
            .map_err(|e| format!("could not send the body: {e}"))?;
    }
    let output = child
        .wait_with_output()
        .await
        .map_err(|e| format!("delivery failed: {e}"))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).trim().to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sealed_secrets_round_trip_and_reject_tampering() {
        init_seal_key("unit-test-secret");
        let sealed = seal("whsec_example").unwrap();
        assert!(!sealed.contains("whsec_example"));
        assert_eq!(open(&sealed).unwrap(), "whsec_example");
        let mut tampered = sealed.clone();
        let last = tampered.pop().unwrap();
        tampered.push(if last == '0' { '1' } else { '0' });
        assert!(open(&tampered).is_err());
    }

    #[test]
    fn hmac_matches_the_rfc_4231_test_vector() {
        assert_eq!(
            hmac_sha256_hex(b"Jefe", b"what do ya want for nothing?"),
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
    }

    #[test]
    fn only_public_https_urls_are_accepted() {
        assert!(validate_url("https://hooks.example.com/tpt").is_ok());
        assert!(validate_url("https://example.com:8443/x?y=1").is_ok());
        assert!(validate_url("http://example.com/tpt").is_err());
        assert!(validate_url("https://localhost/tpt").is_err());
        assert!(validate_url("https://127.0.0.1/tpt").is_err());
        assert!(validate_url("https://10.1.2.3/tpt").is_err());
        assert!(validate_url("https://192.168.1.5/tpt").is_err());
        assert!(validate_url("https://172.20.0.1/tpt").is_err());
        assert!(validate_url("https://172.40.0.1/tpt").is_ok());
        assert!(validate_url("https://[::1]/tpt").is_err());
        assert!(validate_url("https://fcdn.example.com/tpt").is_ok());
        assert!(validate_url("https://user@127.0.0.1/tpt").is_err());
    }
}
