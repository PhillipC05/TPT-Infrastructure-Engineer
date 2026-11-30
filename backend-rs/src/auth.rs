use std::future::Future;
use std::pin::Pin;

use actix_web::{FromRequest, HttpMessage, HttpRequest, dev::Payload, web};
use chrono::{Duration, Utc};
use jsonwebtoken::{Algorithm, DecodingKey, EncodingKey, Header, Validation, decode, encode};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::{ApiError, ApiResult};
use crate::state::AppState;

#[derive(Debug, Clone)]
pub struct AuthUser {
    pub id: Uuid,
    pub organisation_id: Option<Uuid>,
    /// Not read by handlers yet; kept so the identity matches the users row.
    #[allow(dead_code)]
    pub email: String,
    pub first_name: String,
    pub last_name: String,
    /// Lower-case role name as stored in `users.role` (see `require_role`).
    pub role: String,
    pub is_active: bool,
}

/// Roles that may not change organisation data. A viewer is read-only; contractors and
/// suppliers are external parties who will only ever see packages shared with them.
// Not called from handlers yet, so the bin target reports it as dead code. Remove this allow once
// a handler calls `require_write` or `require_role`. Until then nothing enforces these roles.
#[allow(dead_code)]
const READ_ONLY_ROLES: [&str; 3] = ["viewer", "contractor", "supplier"];

// See the note on `READ_ONLY_ROLES`: these helpers are not called from handlers yet.
#[allow(dead_code)]
impl AuthUser {
    pub fn full_name(&self) -> String {
        format!("{} {}", self.first_name, self.last_name)
    }

    pub fn has_role(&self, roles: &[&str]) -> bool {
        roles.iter().any(|r| self.role.eq_ignore_ascii_case(r))
    }

    /// Refuse the request unless the caller's role may change organisation data.
    pub fn require_write(&self) -> ApiResult<()> {
        if self.has_role(&READ_ONLY_ROLES) {
            return Err(ApiError::forbidden(
                "Your role does not allow changing this data",
            ));
        }
        Ok(())
    }

    /// Refuse the request unless the caller has one of `roles` (lower-case names).
    pub fn require_role(&self, roles: &[&str]) -> ApiResult<()> {
        if !self.has_role(roles) {
            return Err(ApiError::forbidden("Your role does not allow this action"));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn user(role: &str) -> AuthUser {
        AuthUser {
            id: Uuid::nil(),
            organisation_id: None,
            email: String::new(),
            first_name: String::new(),
            last_name: String::new(),
            role: role.to_string(),
            is_active: true,
        }
    }

    #[test]
    fn read_only_roles_cannot_write() {
        for role in ["viewer", "contractor", "supplier", "VIEWER"] {
            assert!(user(role).require_write().is_err(), "{role}");
        }
    }

    #[test]
    fn working_roles_can_write() {
        for role in [
            "owner",
            "engineer",
            "surveyor",
            "project_manager",
            "draftsman",
        ] {
            assert!(user(role).require_write().is_ok(), "{role}");
        }
    }

    #[test]
    fn require_role_matches_case_insensitively() {
        assert!(user("Owner").require_role(&["owner"]).is_ok());
        assert!(user("engineer").require_role(&["owner"]).is_err());
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Claims {
    pub sub: String,
    pub exp: i64,
}

pub fn hash_password(password: &str) -> ApiResult<String> {
    bcrypt::hash(password, bcrypt::DEFAULT_COST)
        .map_err(|e| ApiError::internal(format!("password hashing failed: {e}")))
}

pub fn verify_password(password: &str, hash: &str) -> bool {
    bcrypt::verify(password, hash).unwrap_or(false)
}

pub fn create_access_token(user_id: Uuid, secret: &str, expire_minutes: i64) -> ApiResult<String> {
    let exp = (Utc::now() + Duration::minutes(expire_minutes)).timestamp();
    let claims = Claims {
        sub: user_id.to_string(),
        exp,
    };
    let key = EncodingKey::from_secret(secret.as_bytes())
        .map_err(|e| ApiError::internal(format!("token creation failed: {e}")))?;
    encode(&Header::new(Algorithm::HS256), &claims, &key)
        .map_err(|e| ApiError::internal(format!("token creation failed: {e}")))
}

pub fn decode_token(token: &str, secret: &str) -> ApiResult<Uuid> {
    let key = DecodingKey::from_secret(secret.as_bytes())
        .map_err(|_| ApiError::unauthorized("Could not validate credentials"))?;
    let data = decode::<Claims>(token, &key, &Validation::new(Algorithm::HS256))
        .map_err(|_| ApiError::unauthorized("Could not validate credentials"))?;

    Uuid::parse_str(&data.claims.sub)
        .map_err(|_| ApiError::unauthorized("Could not validate credentials"))
}

pub async fn fetch_user(
    conn: &mut sqlx::PgConnection,
    user_id: Uuid,
) -> ApiResult<Option<AuthUser>> {
    let row = sqlx::query_as::<_, AuthUserRow>(
        r#"
        SELECT id, organisation_id, email, first_name, last_name,
               role::text AS role, COALESCE(is_active, TRUE) AS is_active
        FROM users
        WHERE id = $1
        "#,
    )
    .bind(user_id)
    .fetch_optional(&mut *conn)
    .await?;

    Ok(row.map(Into::into))
}

#[derive(sqlx::FromRow)]
struct AuthUserRow {
    id: Uuid,
    organisation_id: Option<Uuid>,
    email: String,
    first_name: String,
    last_name: String,
    role: String,
    is_active: bool,
}

impl From<AuthUserRow> for AuthUser {
    fn from(row: AuthUserRow) -> Self {
        Self {
            id: row.id,
            organisation_id: row.organisation_id,
            email: row.email,
            first_name: row.first_name,
            last_name: row.last_name,
            role: row.role,
            is_active: row.is_active,
        }
    }
}

fn bearer_token(req: &HttpRequest) -> Option<String> {
    let header = req.headers().get("Authorization")?.to_str().ok()?;
    let (scheme, token) = header.split_once(' ')?;
    if scheme.eq_ignore_ascii_case("bearer") && !token.trim().is_empty() {
        Some(token.trim().to_string())
    } else {
        None
    }
}

impl FromRequest for AuthUser {
    type Error = ApiError;
    type Future = Pin<Box<dyn Future<Output = Result<Self, Self::Error>>>>;

    fn from_request(req: &HttpRequest, _payload: &mut Payload) -> Self::Future {
        let token = bearer_token(req);
        let state = req
            .app_data::<web::Data<AppState>>()
            .cloned()
            .ok_or_else(|| ApiError::internal("application state missing"));
        // The request transaction (set by middleware::transaction). Looking the user up on it
        // keeps this from taking a second pool connection while the request holds one.
        let db = req.extensions().get::<crate::tx::Db>().cloned();

        Box::pin(async move {
            let state = state?;
            let token = token.ok_or_else(|| ApiError::unauthorized("Not authenticated"))?;
            let user_id = decode_token(&token, &state.config.secret_key)?;
            let db = db.ok_or_else(|| ApiError::internal("request transaction missing"))?;
            let user = fetch_user(&mut **db.conn().await, user_id)
                .await?
                .ok_or_else(|| ApiError::unauthorized("Could not validate credentials"))?;
            if !user.is_active {
                return Err(ApiError::bad_request("Inactive user"));
            }
            Ok(user)
        })
    }
}
