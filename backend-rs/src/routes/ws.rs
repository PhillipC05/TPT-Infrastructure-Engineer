use actix_web::{HttpRequest, HttpResponse, web};
use actix_ws::Message;
use serde_json::{Value, json};
use tokio::sync::mpsc;
use uuid::Uuid;

use crate::auth::{AuthUser, decode_token, ensure_not_revoked, fetch_user};
use crate::error::{ApiError, ApiResult};
use crate::routes::common::fetch_project;
use crate::state::AppState;
use crate::util::iso_or_now;

/// The subprotocol a browser client offers alongside its token. The server echoes it back.
const SOCKET_PROTOCOL: &str = "tpt.v1";

/// Largest client message accepted. Anything bigger closes the socket.
const MAX_MESSAGE_BYTES: usize = 16 * 1024;

/// Messages allowed per socket per second before the socket is closed.
const MAX_MESSAGES_PER_SECOND: u32 = 100;

/// The token a client sent. Browsers cannot set an Authorization header on a WebSocket, so they
/// send the token as a subprotocol (`Sec-WebSocket-Protocol: tpt.v1, <token>`). The token is
/// never put in the URL, where it would be written to proxy and access logs.
fn socket_token(req: &HttpRequest) -> Option<String> {
    if let Some(value) = req
        .headers()
        .get("Authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|h| {
            h.strip_prefix("Bearer ")
                .or_else(|| h.strip_prefix("bearer "))
        })
    {
        return Some(value.trim().to_string()).filter(|t| !t.is_empty());
    }
    req.headers()
        .get("Sec-WebSocket-Protocol")
        .and_then(|v| v.to_str().ok())?
        .split(',')
        .map(str::trim)
        .find(|p| !p.is_empty() && *p != SOCKET_PROTOCOL)
        .map(str::to_string)
}

/// `GET /api/ws/projects/{project_id}`, with the token in the subprotocol (see [`socket_token`]).
///
/// Authentication and project access are checked *before* the upgrade, so a bad token or
/// foreign project gets a plain 401/403 instead of an accepted-then-closed socket.
pub async fn project_socket(
    req: HttpRequest,
    body: web::Payload,
    path: web::Path<String>,
    state: web::Data<AppState>,
) -> ApiResult<HttpResponse> {
    let token = socket_token(&req).ok_or_else(|| ApiError::unauthorized("Not authenticated"))?;
    let (user_id, token_version) = decode_token(&token, &state.config.secret_key)?;
    // The socket is not wrapped in a request transaction, so it takes its own connection.
    let mut conn = state
        .pool
        .acquire()
        .await
        .map_err(|e| ApiError::internal(format!("database unavailable: {e}")))?;
    let user = fetch_user(&mut conn, user_id)
        .await?
        .filter(|u| u.is_active)
        .ok_or_else(|| ApiError::unauthorized("Could not validate credentials"))?;
    ensure_not_revoked(&user, token_version)?;

    let project_id = path.into_inner();
    let project_uuid =
        Uuid::parse_str(&project_id).map_err(|_| ApiError::forbidden("Project not accessible"))?;
    fetch_project(&mut conn, project_uuid, user.organisation_id)
        .await
        .map_err(|_| ApiError::forbidden("Project not accessible"))?;

    let (mut response, mut session, mut stream) = actix_ws::handle(&req, body)
        .map_err(|e| ApiError::internal(format!("ws upgrade failed: {e}")))?;
    if req
        .headers()
        .get("Sec-WebSocket-Protocol")
        .is_some_and(|v| v.to_str().unwrap_or("").contains(SOCKET_PROTOCOL))
    {
        response.headers_mut().insert(
            actix_web::http::header::HeaderName::from_static("sec-websocket-protocol"),
            actix_web::http::header::HeaderValue::from_static(SOCKET_PROTOCOL),
        );
    }

    let (tx, mut rx) = mpsc::unbounded_channel::<String>();
    let user_name = user.full_name();
    let user_id_str = user.id.to_string();
    let (conn_id, _presence) = state.ws.register(&project_id, &user_id_str, &user_name, tx);

    // Join announcement to everyone else, then presence + active locks to the newcomer.
    state.ws.broadcast(
        &project_id,
        &json!({
            "type": "user_joined",
            "user_id": user_id_str,
            "name": user_name,
            "timestamp": iso_or_now(None),
        }),
        Some(conn_id),
    );
    state.ws.send_to(
        &project_id,
        conn_id,
        &json!({
            "type": "presence_list",
            "users": state.ws.presence_list(&project_id),
        }),
    );
    state.ws.send_to(
        &project_id,
        conn_id,
        &json!({
            "type": "active_locks",
            "locks": state.ws.locks_for_project(&project_id),
        }),
    );

    let app = state.clone();
    actix_web::rt::spawn(async move {
        // A one-second window for the per-socket message rate.
        let mut window_start = std::time::Instant::now();
        let mut window_count = 0_u32;
        loop {
            tokio::select! {
                outbound = rx.recv() => {
                    let Some(text) = outbound else { break };
                    if session.text(text).await.is_err() {
                        break;
                    }
                }
                inbound = stream.recv() => {
                    match inbound {
                        Some(Ok(Message::Text(text))) => {
                            if text.len() > MAX_MESSAGE_BYTES {
                                break;
                            }
                            if window_start.elapsed() >= std::time::Duration::from_secs(1) {
                                window_start = std::time::Instant::now();
                                window_count = 0;
                            }
                            window_count += 1;
                            if window_count > MAX_MESSAGES_PER_SECOND {
                                break;
                            }
                            match serde_json::from_str::<Value>(&text) {
                                Ok(data) => {
                                    handle_message(&app, &project_id, conn_id, &data, &user).await;
                                }
                                Err(_) => continue,
                            }
                        }
                        Some(Ok(Message::Ping(bytes))) => {
                            if session.pong(&bytes).await.is_err() {
                                break;
                            }
                        }
                        Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break,
                        Some(Ok(_)) => {}
                    }
                }
            }
        }

        // Disconnect: drop presence, release this user's locks, announce departure.
        if let Some(presence) = app.ws.unregister(&project_id, conn_id) {
            app.ws.broadcast(
                &project_id,
                &json!({
                    "type": "user_left",
                    "user_id": presence.user_id,
                    "name": presence.name,
                    "timestamp": iso_or_now(None),
                }),
                None,
            );
        }
        let _ = session.close(None).await;
    });

    Ok(response)
}

/// Document types a client may lock. Anything else is ignored, so a socket cannot create locks on
/// arbitrary strings.
const LOCKABLE_TYPES: &[&str] = &[
    "design", "estimate", "task", "report", "document", "drawing",
];

/// A lock target is a short id of letters, digits and `-_.:`, and a known document type.
fn valid_lock_target(document_id: &str, document_type: &str) -> bool {
    !document_id.is_empty()
        && document_id.len() <= 100
        && document_id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ':'))
        && LOCKABLE_TYPES.contains(&document_type)
}

/// Dispatches one client message. Mirrors `ConnectionManager.handle_message` in the Python backend.
async fn handle_message(
    state: &AppState,
    project_id: &str,
    conn_id: u64,
    data: &Value,
    user: &AuthUser,
) {
    let user_id = user.id.to_string();
    let user_name = user.full_name();
    let kind = data.get("type").and_then(Value::as_str).unwrap_or("");

    match kind {
        "cursor_update" => {
            let x = data.get("x").and_then(Value::as_f64);
            let y = data.get("y").and_then(Value::as_f64);
            let page = data.get("page").and_then(Value::as_str).map(str::to_string);
            if state
                .ws
                .update_cursor(project_id, conn_id, x, y, page.clone())
                .is_some()
            {
                state.ws.broadcast(
                    project_id,
                    &json!({
                        "type": "cursor_position",
                        "user_id": user_id,
                        "x": x,
                        "y": y,
                        "page": page,
                    }),
                    Some(conn_id),
                );
            }
        }
        "lock_document" => {
            let document_id = data
                .get("document_id")
                .and_then(Value::as_str)
                .unwrap_or("");
            let document_type = data
                .get("document_type")
                .and_then(Value::as_str)
                .unwrap_or("");
            if !valid_lock_target(document_id, document_type) {
                return;
            }
            match state.ws.try_lock(
                project_id,
                document_id,
                document_type,
                (&user_id, &user_name),
                conn_id,
            ) {
                Ok(lock) => {
                    state.ws.broadcast(
                        project_id,
                        &json!({"type": "document_locked", "lock": lock}),
                        None,
                    );
                    state.ws.send_to(
                        project_id,
                        conn_id,
                        &json!({"type": "lock_granted", "document_id": document_id}),
                    );
                }
                Err(existing) => {
                    state.ws.send_to(
                        project_id,
                        conn_id,
                        &json!({
                            "type": "lock_denied",
                            "document_id": document_id,
                            "held_by": existing.user_name,
                        }),
                    );
                }
            }
        }
        "unlock_document" => {
            let document_id = data
                .get("document_id")
                .and_then(Value::as_str)
                .unwrap_or("");
            if state.ws.unlock(project_id, document_id, &user_id) {
                state.ws.broadcast(
                    project_id,
                    &json!({"type": "document_unlocked", "document_id": document_id}),
                    None,
                );
            }
        }
        "activity_event" => {
            // Only a live notice to other viewers. The audit trail is written by the REST
            // handlers, so a client cannot write audit rows through this socket. The `source`
            // field marks the event as client-reported.
            let action = data.get("action").and_then(Value::as_str);
            let entity_type = data.get("entity_type").and_then(Value::as_str);
            let entity_id = data.get("entity_id").and_then(Value::as_str);
            state.ws.broadcast(
                project_id,
                &json!({
                    "type": "activity",
                    "source": "client",
                    "user_id": user_id,
                    "user_name": user_name,
                    "action": action,
                    "entity_type": entity_type,
                    "entity_id": entity_id,
                    "timestamp": iso_or_now(None),
                }),
                Some(conn_id),
            );
        }
        "typing_start" | "typing_stop" => {
            let typing = kind == "typing_start";
            state.ws.set_typing(project_id, conn_id, typing);
            state.ws.broadcast(
                project_id,
                &json!({"type": "typing_status", "user_id": user_id, "is_typing": typing}),
                Some(conn_id),
            );
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::valid_lock_target;

    #[test]
    fn lock_targets_must_be_known_types_and_plain_ids() {
        assert!(valid_lock_target("drawing-17", "design"));
        assert!(valid_lock_target("a.b:c_d", "task"));
        assert!(!valid_lock_target("", "design"));
        assert!(!valid_lock_target("x".repeat(101).as_str(), "design"));
        assert!(!valid_lock_target("has space", "design"));
        assert!(!valid_lock_target("drawing-17", "anything"));
        assert!(!valid_lock_target("<script>", "design"));
    }
}
