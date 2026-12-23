use axum::{
    extract::State,
    http::{HeaderMap, StatusCode, header},
    response::{AppendHeaders, IntoResponse},
};

use super::extract::Json;
use crate::{
    auth::{self, CurrentUser},
    error::{AppError, AppResult, ErrorBody},
    services::users::{self, LoginRequest, PasswordChange},
    state::AppState,
};

/// Sign in with email and password; sets the session cookie.
#[utoipa::path(post, path = "/api/v1/auth/login", tag = "auth", request_body = LoginRequest,
    responses((status = 200, description = "Signed in; `Set-Cookie` carries the session", body = CurrentUser),
              (status = 422, description = "Wrong email or password", body = ErrorBody)))]
pub async fn login(
    State(state): State<AppState>,
    Json(input): Json<LoginRequest>,
) -> AppResult<impl IntoResponse> {
    let ttl = state.config.session_ttl_hours;
    let (user, token) = users::login(&state.pool, input, ttl).await?;
    let cookie = auth::session_cookie(&token, ttl * 3600, state.config.cookie_secure);
    Ok((AppendHeaders([(header::SET_COOKIE, cookie)]), Json(user)))
}

/// Sign out: deletes the session and clears the cookie.
#[utoipa::path(post, path = "/api/v1/auth/logout", tag = "auth",
    responses((status = 204, description = "Signed out")))]
pub async fn logout(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> AppResult<impl IntoResponse> {
    if let Some(token) = auth::token_from_headers(&headers) {
        users::logout(&state.pool, &token).await?;
    }
    let cookie = auth::clear_session_cookie(state.config.cookie_secure);
    Ok((
        StatusCode::NO_CONTENT,
        AppendHeaders([(header::SET_COOKIE, cookie)]),
    ))
}

/// The signed-in user.
#[utoipa::path(get, path = "/api/v1/auth/me", tag = "auth", security(("session" = [])),
    responses((status = 200, body = CurrentUser), (status = 401, body = ErrorBody)))]
pub async fn me(user: CurrentUser) -> Json<CurrentUser> {
    Json(user)
}

#[derive(serde::Serialize, utoipa::ToSchema)]
pub struct Session {
    /// The signed-in user, or `null` when there is no valid session.
    pub user: Option<CurrentUser>,
}

/// Who is signed in, if anyone. Always 200, so the web app can check without logging an error.
#[utoipa::path(get, path = "/api/v1/auth/session", tag = "auth",
    responses((status = 200, body = Session)))]
pub async fn session(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> AppResult<Json<Session>> {
    Ok(Json(Session {
        user: auth::user_from_headers(&state, &headers).await?,
    }))
}

/// Change your own password; your other sessions are signed out.
#[utoipa::path(post, path = "/api/v1/auth/password", tag = "auth", security(("session" = [])),
    request_body = PasswordChange,
    responses((status = 204, description = "Password changed"), (status = 422, body = ErrorBody)))]
pub async fn change_password(
    State(state): State<AppState>,
    user: CurrentUser,
    headers: HeaderMap,
    Json(input): Json<PasswordChange>,
) -> AppResult<StatusCode> {
    let token = auth::token_from_headers(&headers).ok_or(AppError::Unauthenticated)?;
    users::change_password(&state.pool, &user, &token, input).await?;
    Ok(StatusCode::NO_CONTENT)
}
