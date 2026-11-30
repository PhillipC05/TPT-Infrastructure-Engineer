use actix_web::{HttpRequest, HttpResponse, web};
use serde_json::{Value, json};
use sqlx::AssertSqlSafe;
use uuid::Uuid;

use crate::audit::{self, AuditContext};
use crate::auth::{AuthUser, create_access_token, hash_password, verify_password};
use crate::dto::{LoginForm, UserCreate, UserRow, UserUpdate, user_json, user_me_json};
use crate::error::{ApiError, ApiResult};
use crate::routes::common::USER_COLUMNS;
use crate::state::AppState;
use crate::tx::Db;

fn client_key(req: &HttpRequest) -> String {
    crate::client_ip::client_ip(req)
        .map(|ip| ip.to_string())
        .unwrap_or_else(|| "unknown".to_string())
}

/// Emails are matched without regard to case and surrounding spaces. Stored emails are lower case.
pub fn normalise_email(email: &str) -> String {
    email.trim().to_lowercase()
}

/// Refuses the request with 429 once the caller has used up `limit` requests in the last minute.
pub fn enforce_rate_limit(state: &AppState, req: &HttpRequest, limit: u32) -> ApiResult<()> {
    if rate_limited(state, req, limit) {
        return Err(ApiError::too_many_requests("Rate limit exceeded"));
    }
    Ok(())
}

pub fn rate_limited(state: &AppState, req: &HttpRequest, limit: u32) -> bool {
    if state.config.testing {
        return false;
    }
    !state.rate.check(&client_key(req), limit)
}

pub async fn health() -> HttpResponse {
    HttpResponse::Ok().json(json!({"status": "healthy", "version": "1.0.0"}))
}

pub async fn login(
    state: web::Data<AppState>,
    db: Db,
    req: HttpRequest,
    form: web::Form<LoginForm>,
) -> ApiResult<HttpResponse> {
    if rate_limited(&state, &req, 10) {
        return Ok(HttpResponse::TooManyRequests()
            .json(json!({"detail": "Rate limit exceeded", "status_code": 429})));
    }

    #[derive(sqlx::FromRow)]
    struct LoginRow {
        id: Uuid,
        hashed_password: String,
        role: String,
        first_name: String,
        last_name: String,
        is_active: bool,
        token_version: i32,
    }

    let row = sqlx::query_as::<_, LoginRow>(
        "SELECT id, hashed_password, role::text AS role, first_name, last_name, \
         COALESCE(is_active, TRUE) AS is_active, token_version \
         FROM users WHERE lower(email) = $1",
    )
    .bind(normalise_email(&form.username))
    .fetch_optional(&mut **db.conn().await)
    .await?;

    let Some(user) = row else {
        return Ok(HttpResponse::Unauthorized()
            .insert_header(("WWW-Authenticate", "Bearer"))
            .json(json!({
                "detail": "Incorrect email or password",
                "status_code": 401
            })));
    };

    if !verify_password(&form.password, &user.hashed_password) {
        return Ok(HttpResponse::Unauthorized()
            .insert_header(("WWW-Authenticate", "Bearer"))
            .json(json!({
                "detail": "Incorrect email or password",
                "status_code": 401
            })));
    }

    // Checked after the password, so a wrong password gets the same answer for any account.
    if !user.is_active {
        return Err(ApiError::forbidden(
            "This account is inactive. An organisation owner must activate it.",
        ));
    }

    let token = create_access_token(
        user.id,
        user.token_version,
        &state.config.secret_key,
        state.config.token_expire_minutes,
    )?;

    Ok(HttpResponse::Ok().json(json!({
        "access_token": token,
        "token_type": "bearer",
        "user_id": user.id.to_string(),
        "role": user.role,
        "name": format!("{} {}", user.first_name, user.last_name),
    })))
}

pub async fn register(
    state: web::Data<AppState>,
    db: Db,
    req: HttpRequest,
    body: web::Json<UserCreate>,
) -> ApiResult<HttpResponse> {
    if rate_limited(&state, &req, 5) {
        return Ok(HttpResponse::TooManyRequests()
            .json(json!({"detail": "Rate limit exceeded", "status_code": 429})));
    }

    body.validate()?;
    let email = normalise_email(&body.email);

    let existing: Option<(Uuid,)> = sqlx::query_as("SELECT id FROM users WHERE lower(email) = $1")
        .bind(&email)
        .fetch_optional(&mut **db.conn().await)
        .await?;
    if existing.is_some() {
        return Err(ApiError::conflict("User with this email already exists"));
    }

    // Every account belongs to an organisation. A new organisation makes its creator the owner,
    // who is active at once. Joining an existing one is a request: the account starts inactive
    // as a viewer, and an owner activates it and sets the role.
    let (org_id, role, is_active) = if let Some(candidate) = body.organisation_id {
        let org: Option<(Uuid,)> = sqlx::query_as(
            "SELECT id FROM organisations WHERE id = $1 AND COALESCE(is_active, TRUE) = TRUE",
        )
        .bind(candidate)
        .fetch_optional(&mut **db.conn().await)
        .await?;
        if org.is_none() {
            return Err(ApiError::not_found("Organisation not found or inactive"));
        }
        (Some(candidate), "viewer", false)
    } else if let Some(ref name) = body.organisation_name {
        let (new_org,): (Uuid,) =
            sqlx::query_as("INSERT INTO organisations (name) VALUES ($1) RETURNING id")
                .bind(name)
                .fetch_one(&mut **db.conn().await)
                .await?;
        (Some(new_org), "owner", true)
    } else {
        return Err(ApiError::validation(
            "organisation_name",
            "give an organisation name to create one, or an organisation id to request access",
        ));
    };

    let hashed = hash_password(&body.password)?;

    let sql = format!(
        "INSERT INTO users (email, hashed_password, first_name, last_name, organisation_id, role, \
         is_active) VALUES ($1, $2, $3, $4, $5, $6::user_role, $7) RETURNING {USER_COLUMNS}"
    );
    let user = sqlx::query_as::<_, UserRow>(AssertSqlSafe(sql))
        .bind(&email)
        .bind(&hashed)
        .bind(&body.first_name)
        .bind(&body.last_name)
        .bind(org_id)
        .bind(role)
        .bind(is_active)
        .fetch_one(&mut **db.conn().await)
        .await?;

    sqlx::query(
        "INSERT INTO user_permissions (user_id, module, can_read, can_write) VALUES \
         ($1, 'projects', TRUE, FALSE), ($1, 'documents', TRUE, FALSE), ($1, 'assets', TRUE, FALSE)",
    )
    .bind(user.id)
    .execute(&mut **db.conn().await)
    .await?;

    let ctx = AuditContext::from_request(&req, None);
    let ctx = AuditContext {
        user_id: Some(user.id),
        organisation_id: user.organisation_id,
        ..ctx
    };
    audit::log_create(
        &mut **db.conn().await,
        &ctx,
        "user",
        Some(user.id),
        json!({
            "email": user.email,
            "first_name": user.first_name,
            "last_name": user.last_name,
            "organisation_id": user.organisation_id.map(|v| v.to_string()),
        }),
    )
    .await?;

    Ok(HttpResponse::Created().json(user_json(&user)))
}

pub async fn read_me(db: Db, user: AuthUser) -> ApiResult<HttpResponse> {
    let sql = format!("SELECT {USER_COLUMNS} FROM users WHERE id = $1");
    let row = sqlx::query_as::<_, UserRow>(AssertSqlSafe(sql))
        .bind(user.id)
        .fetch_optional(&mut **db.conn().await)
        .await?
        .ok_or_else(|| ApiError::unauthorized("Could not validate credentials"))?;
    Ok(HttpResponse::Ok().json(user_me_json(&row)))
}

pub async fn update_me(
    db: Db,
    state: web::Data<AppState>,
    req: HttpRequest,
    user: AuthUser,
    body: web::Json<UserUpdate>,
) -> ApiResult<HttpResponse> {
    enforce_rate_limit(&state, &req, 10)?;
    body.validate()?;
    if crate::dto::no_fields_set(&*body) {
        return Err(ApiError::validation("body", "no fields to update"));
    }

    let sql = format!("SELECT {USER_COLUMNS} FROM users WHERE id = $1");
    let current = sqlx::query_as::<_, UserRow>(AssertSqlSafe(sql))
        .bind(user.id)
        .fetch_optional(&mut **db.conn().await)
        .await?
        .ok_or_else(|| ApiError::unauthorized("Could not validate credentials"))?;

    let mut hashed = current.hashed_password.clone();

    if let Some(ref new_password) = body.new_password {
        let Some(ref current_password) = body.current_password else {
            return Err(ApiError::bad_request(
                "current_password is required to set a new password",
            ));
        };
        if !verify_password(current_password, &current.hashed_password) {
            return Err(ApiError::bad_request("Current password is incorrect"));
        }
        hashed = hash_password(new_password)?;
    }

    let first_name = body
        .first_name
        .clone()
        .unwrap_or(current.first_name.clone());
    let last_name = body.last_name.clone().unwrap_or(current.last_name.clone());

    // A new password makes every token issued before now invalid (see `auth::ensure_not_revoked`).
    let password_changed = body.new_password.is_some();
    let sql = format!(
        "UPDATE users SET first_name = $2, last_name = $3, hashed_password = $4, \
         token_version = token_version + CASE WHEN $5 THEN 1 ELSE 0 END \
         WHERE id = $1 RETURNING {USER_COLUMNS}"
    );
    let updated = sqlx::query_as::<_, UserRow>(AssertSqlSafe(sql))
        .bind(user.id)
        .bind(&first_name)
        .bind(&last_name)
        .bind(&hashed)
        .bind(password_changed)
        .fetch_one(&mut **db.conn().await)
        .await?;

    let ctx = AuditContext::from_request(&req, Some(&user));
    audit::log_update(
        &mut **db.conn().await,
        &ctx,
        "user",
        Some(user.id),
        json!({}),
        json!({"first_name": updated.first_name, "last_name": updated.last_name}),
    )
    .await?;

    Ok(HttpResponse::Ok().json(user_json(&updated)))
}

pub async fn ai_assist(
    state: web::Data<AppState>,
    req: HttpRequest,
    _user: AuthUser,
    body: web::Json<Value>,
) -> ApiResult<HttpResponse> {
    enforce_rate_limit(&state, &req, 20)?;
    let prompt = body
        .get("prompt")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    if prompt.is_empty() {
        return Err(ApiError::bad_request("prompt is required"));
    }
    let context_type = body
        .get("context_type")
        .and_then(Value::as_str)
        .unwrap_or("engineering_assistant");

    match state.ai.generate(&prompt, context_type).await {
        Ok(result) => Ok(HttpResponse::Ok().json(json!({"result": result}))),
        Err(err) => {
            tracing::warn!(error = %err, "AI assist failed");
            Err(ApiError::new(
                actix_web::http::StatusCode::SERVICE_UNAVAILABLE,
                "AI assistant is unavailable. Please configure an AI provider API key.",
            ))
        }
    }
}
