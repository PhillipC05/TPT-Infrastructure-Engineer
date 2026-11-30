use actix_web::{HttpRequest, HttpResponse, web};
use actix_ws::Message;
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::sync::mpsc;
use uuid::Uuid;

use crate::audit::{self, AuditContext};
use crate::auth::{AuthUser, decode_token, fetch_user};
use crate::error::{ApiError, ApiResult};
use crate::routes::common::fetch_project;
use crate::state::AppState;
use crate::util::iso_or_now;

#[derive(Deserialize)]
pub struct TokenQuery {
    pub token: String,
}

/// `GET /api/ws/projects/{project_id}?token=JWT`
///
/// Authentication and project access are checked *before* the upgrade, so a bad token or
/// foreign project gets a plain 401/403 instead of an accepted-then-closed socket.
pub async fn project_socket(
    req: HttpRequest,
    body: web::Payload,
    path: web::Path<String>,
    query: web::Query<TokenQuery>,
    state: web::Data<AppState>,
) -> ApiResult<HttpResponse> {
    let user_id = decode_token(&query.token, &state.config.secret_key)?;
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

    let project_id = path.into_inner();
    let project_uuid =
        Uuid::parse_str(&project_id).map_err(|_| ApiError::forbidden("Project not accessible"))?;
    fetch_project(&mut conn, project_uuid, user.organisation_id)
        .await
        .map_err(|_| ApiError::forbidden("Project not accessible"))?;

    let (response, mut session, mut stream) = actix_ws::handle(&req, body)
        .map_err(|e| ApiError::internal(format!("ws upgrade failed: {e}")))?;

    let (tx, mut rx) = mpsc::unbounded_channel::<String>();
    let user_name = user.full_name();
    let user_id_str = user.id.to_string();
    let (conn_id, _presence) = state.ws.register(&project_id, &user_id_str, &user_name, tx);
    let ctx = AuditContext::from_request(&req, Some(&user));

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
                            match serde_json::from_str::<Value>(&text) {
                                Ok(data) => {
                                    handle_message(&app, &project_id, conn_id, &data, &user, &ctx).await;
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

/// Dispatches one client message. Mirrors `ConnectionManager.handle_message` in the Python backend.
async fn handle_message(
    state: &AppState,
    project_id: &str,
    conn_id: u64,
    data: &Value,
    user: &AuthUser,
    ctx: &AuditContext,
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
            match state
                .ws
                .try_lock(document_id, document_type, &user_id, &user_name)
            {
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
            if state.ws.unlock(document_id, &user_id) {
                state.ws.broadcast(
                    project_id,
                    &json!({"type": "document_unlocked", "document_id": document_id}),
                    None,
                );
            }
        }
        "activity_event" => {
            let action = data.get("action").and_then(Value::as_str);
            let entity_type = data.get("entity_type").and_then(Value::as_str);
            let entity_id = data.get("entity_id").and_then(Value::as_str);
            state.ws.broadcast(
                project_id,
                &json!({
                    "type": "activity",
                    "user_id": user_id,
                    "user_name": user_name,
                    "action": action,
                    "entity_type": entity_type,
                    "entity_id": entity_id,
                    "timestamp": iso_or_now(None),
                }),
                None,
            );
            if let Some(action) = action {
                let entity_uuid = entity_id.and_then(|id| Uuid::parse_str(id).ok());
                let mut audit_conn = match state.pool.acquire().await {
                    Ok(conn) => conn,
                    Err(e) => {
                        tracing::warn!(error = ?e, "activity audit skipped: no connection");
                        return;
                    }
                };
                if let Err(e) = audit::record(
                    &mut audit_conn,
                    ctx,
                    action,
                    entity_type,
                    entity_uuid,
                    None,
                    None,
                )
                .await
                {
                    tracing::warn!(error = ?e, "activity audit write failed");
                }
            }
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
