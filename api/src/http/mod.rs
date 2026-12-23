//! Routing, middleware and the thin HTTP handlers.

pub mod auth;
pub mod canned;
pub mod customers;
pub mod extract;
pub mod public;
pub mod reports;
pub mod settings;
pub mod tickets;
pub mod users;

use axum::{
    Router,
    extract::Request,
    http::{HeaderName, Method, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{delete, get, patch, post},
};
use tower_http::{
    request_id::{MakeRequestUuid, PropagateRequestIdLayer, SetRequestIdLayer},
    trace::TraceLayer,
};

use crate::{error::AppError, openapi::ApiDoc, state::AppState};

/// Header the web app sends on every state-changing request. Browsers won't add
/// a custom header to a cross-site request without a CORS preflight, which this
/// API never approves, so its presence proves the request came from our origin.
pub const CSRF_HEADER: &str = "x-deskclock-csrf";

async fn require_csrf_header(req: Request, next: Next) -> Response {
    let safe = matches!(*req.method(), Method::GET | Method::HEAD | Method::OPTIONS);
    if safe || req.headers().contains_key(CSRF_HEADER) {
        next.run(req).await
    } else {
        AppError::Forbidden(format!("Missing {CSRF_HEADER} header")).into_response()
    }
}

async fn not_found() -> AppError {
    AppError::NotFound("Endpoint")
}

async fn openapi_json() -> impl IntoResponse {
    use utoipa::OpenApi;
    (StatusCode::OK, axum::Json(ApiDoc::openapi()))
}

pub fn router(state: AppState) -> Router {
    let api = Router::new()
        .route("/health", get(public::health))
        .route("/openapi.json", get(openapi_json))
        .route("/public/workspace", get(public::workspace))
        .route("/public/requests", post(public::submit))
        .route("/auth/login", post(auth::login))
        .route("/auth/logout", post(auth::logout))
        .route("/auth/me", get(auth::me))
        .route("/auth/session", get(auth::session))
        .route("/auth/password", post(auth::change_password))
        .route("/users", get(users::list).post(users::create))
        .route("/users/{id}", patch(users::update))
        .route("/customers", get(customers::list).post(customers::create))
        .route(
            "/customers/{id}",
            get(customers::get)
                .patch(customers::update)
                .delete(customers::delete),
        )
        .route("/tickets", get(tickets::list).post(tickets::create))
        .route("/tickets/{id}", get(tickets::get).patch(tickets::update))
        .route("/tickets/{id}/status", post(tickets::change_status))
        .route("/tickets/{id}/messages", post(tickets::add_message))
        .route("/dashboard", get(reports::dashboard))
        .route("/reports/sla", get(reports::sla))
        .route("/settings", get(settings::get).put(settings::put))
        .route(
            "/settings/business-hours",
            get(settings::get_hours).put(settings::put_hours),
        )
        .route(
            "/settings/holidays",
            get(settings::list_holidays).post(settings::add_holiday),
        )
        .route("/settings/holidays/{id}", delete(settings::delete_holiday))
        .route(
            "/settings/sla-policies",
            get(settings::list_policies).put(settings::put_policies),
        )
        .route("/canned-responses", get(canned::list).post(canned::create))
        .route(
            "/canned-responses/{id}",
            patch(canned::update).delete(canned::delete),
        )
        .fallback(not_found)
        .layer(middleware::from_fn(require_csrf_header));

    let request_id = HeaderName::from_static("x-request-id");
    Router::new()
        .nest("/api/v1", api)
        .fallback(not_found)
        .layer(TraceLayer::new_for_http())
        .layer(PropagateRequestIdLayer::new(request_id.clone()))
        .layer(SetRequestIdLayer::new(request_id, MakeRequestUuid))
        .with_state(state)
}
