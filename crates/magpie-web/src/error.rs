use axum::{
    http::StatusCode,
    response::{Html, IntoResponse, Response},
};

use crate::ui;

#[derive(Debug, thiserror::Error)]
pub enum WebError {
    #[error("authentication required")]
    Unauthorized,
    #[error("{0}")]
    Forbidden(String),
    #[error("not found")]
    NotFound,
    #[error("{0}")]
    BadRequest(String),
    #[error("{0}")]
    RateLimited(String),
    #[error("internal error: {0}")]
    Internal(#[from] anyhow::Error),
    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),
    #[error("key error: {0}")]
    Key(#[from] magpie_auth::keyring::KeyringError),
    #[error("password error: {0}")]
    Password(#[from] magpie_auth::password::PasswordError),
}

impl WebError {
    fn status_and_title(&self) -> (StatusCode, &'static str) {
        match self {
            Self::Unauthorized => (StatusCode::UNAUTHORIZED, "Sign in required"),
            Self::Forbidden(_) => (StatusCode::FORBIDDEN, "Not allowed"),
            Self::NotFound => (StatusCode::NOT_FOUND, "Not found"),
            Self::BadRequest(_) => (StatusCode::BAD_REQUEST, "Bad request"),
            Self::RateLimited(_) => (StatusCode::TOO_MANY_REQUESTS, "Too many attempts"),
            _ => (StatusCode::INTERNAL_SERVER_ERROR, "Server error"),
        }
    }
}

impl IntoResponse for WebError {
    fn into_response(self) -> Response {
        let (status, title) = self.status_and_title();
        let message = match &self {
            Self::Internal(err) => {
                tracing::error!(error = %err, "internal error");
                "Internal error.".to_string()
            }
            Self::Database(err) => {
                tracing::error!(error = %err, "database error");
                "Database error.".to_string()
            }
            other => other.to_string(),
        };

        let page = ui::auth::error(status.as_u16(), title, &message);
        (status, Html(page)).into_response()
    }
}
