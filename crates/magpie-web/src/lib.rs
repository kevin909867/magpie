//! HTTP layer: axum router, session-backed login and server-rendered Leptos views.

pub mod error;
pub mod intake;
pub mod routes;
pub mod state;
pub mod ui;
pub mod views;

pub use routes::build_router;
pub use state::AppState;
