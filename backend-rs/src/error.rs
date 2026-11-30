use actix_web::{HttpResponse, ResponseError, http::StatusCode};
use serde_json::{Value, json};
use std::fmt;

#[derive(Debug)]
pub enum ApiError {
    Http { status: StatusCode, detail: Value },
    Validation(Vec<Value>),
    Database(sqlx::Error),
    Internal(String),
}

impl ApiError {
    pub fn new(status: StatusCode, detail: impl Into<String>) -> Self {
        Self::Http {
            status,
            detail: Value::String(detail.into()),
        }
    }

    pub fn bad_request(detail: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, detail)
    }

    pub fn unauthorized(detail: impl Into<String>) -> Self {
        Self::new(StatusCode::UNAUTHORIZED, detail)
    }

    pub fn forbidden(detail: impl Into<String>) -> Self {
        Self::new(StatusCode::FORBIDDEN, detail)
    }

    pub fn not_found(detail: impl Into<String>) -> Self {
        Self::new(StatusCode::NOT_FOUND, detail)
    }

    pub fn too_many_requests(detail: impl Into<String>) -> Self {
        Self::new(StatusCode::TOO_MANY_REQUESTS, detail)
    }

    pub fn conflict(detail: impl Into<String>) -> Self {
        Self::new(StatusCode::CONFLICT, detail)
    }

    pub fn unprocessable(detail: impl Into<String>) -> Self {
        Self::new(StatusCode::UNPROCESSABLE_ENTITY, detail)
    }

    pub fn validation(field: &str, message: impl Into<String>) -> Self {
        Self::Validation(vec![json!({
            "loc": ["body", field],
            "msg": message.into(),
            "type": "value_error",
        })])
    }

    pub fn internal(detail: impl Into<String>) -> Self {
        Self::Internal(detail.into())
    }

    pub fn status(&self) -> StatusCode {
        match self {
            Self::Http { status, .. } => *status,
            Self::Validation(_) => StatusCode::UNPROCESSABLE_ENTITY,
            Self::Database(_) | Self::Internal(_) => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Http { status, detail } => write!(f, "{status}: {detail}"),
            Self::Validation(items) => write!(f, "validation error: {items:?}"),
            Self::Database(err) => write!(f, "database error: {err}"),
            Self::Internal(msg) => write!(f, "internal error: {msg}"),
        }
    }
}

impl std::error::Error for ApiError {}

impl From<sqlx::Error> for ApiError {
    fn from(err: sqlx::Error) -> Self {
        Self::Database(err)
    }
}

impl ResponseError for ApiError {
    fn status_code(&self) -> StatusCode {
        self.status()
    }

    fn error_response(&self) -> HttpResponse {
        let status = self.status();
        let detail = match self {
            Self::Http { detail, .. } => detail.clone(),
            Self::Validation(items) => Value::Array(items.clone()),
            Self::Database(err) => {
                tracing::error!(error = %err, "database error");
                Value::String("An unexpected error occurred".to_string())
            }
            Self::Internal(msg) => {
                tracing::error!(error = %msg, "internal error");
                Value::String("An unexpected error occurred".to_string())
            }
        };

        HttpResponse::build(status).json(json!({
            "detail": detail,
            "status_code": status.as_u16(),
        }))
    }
}

pub type ApiResult<T> = Result<T, ApiError>;
