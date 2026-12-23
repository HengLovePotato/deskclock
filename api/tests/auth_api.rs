//! Sign-in, sessions, CSRF, team management and authorization.

mod common;

use axum::http::{Method, StatusCode};
use common::{PASSWORD, TestApp};
use serde_json::json;
use sqlx::PgPool;

#[sqlx::test(migrator = "deskclock_api::MIGRATOR")]
async fn health_reports_database_ok(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let res = app.request(Method::GET, "/api/v1/health", None, None).await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.body, json!({"status": "ok", "database": "ok"}));
}

#[sqlx::test(migrator = "deskclock_api::MIGRATOR")]
async fn login_sets_http_only_cookie_and_me_returns_the_user(pool: PgPool) {
    let app = TestApp::new(pool).await;
    app.insert_user("ada@example.com", "Ada", "admin").await;
    let res = app
        .request(
            Method::POST,
            "/api/v1/auth/login",
            None,
            Some(json!({"email": " ADA@example.com ", "password": PASSWORD})),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK);
    let cookie = res.set_cookie.unwrap();
    assert!(cookie.starts_with("deskclock_session="));
    assert!(cookie.contains("HttpOnly") && cookie.contains("SameSite=Lax"));
    let me = app
        .get("/api/v1/auth/me", cookie.split(';').next().unwrap())
        .await;
    assert_eq!(me.status, StatusCode::OK);
    assert_eq!(me.body["email"], "ada@example.com");
    assert_eq!(me.body["role"], "admin");
}

#[sqlx::test(migrator = "deskclock_api::MIGRATOR")]
async fn wrong_password_and_unknown_email_get_the_same_answer(pool: PgPool) {
    let app = TestApp::new(pool).await;
    app.insert_user("ada@example.com", "Ada", "agent").await;
    let wrong = app
        .request(
            Method::POST,
            "/api/v1/auth/login",
            None,
            Some(json!({"email": "ada@example.com", "password": "nope-nope-nope"})),
        )
        .await;
    let unknown = app
        .request(
            Method::POST,
            "/api/v1/auth/login",
            None,
            Some(json!({"email": "who@example.com", "password": PASSWORD})),
        )
        .await;
    assert_eq!(wrong.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(wrong.body, unknown.body);
    assert!(wrong.set_cookie.is_none());
}

#[sqlx::test(migrator = "deskclock_api::MIGRATOR")]
async fn logout_ends_the_session(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (_, cookie) = app.admin().await;
    let out = app
        .request(Method::POST, "/api/v1/auth/logout", Some(&cookie), None)
        .await;
    assert_eq!(out.status, StatusCode::NO_CONTENT);
    assert!(out.set_cookie.unwrap().contains("Max-Age=0"));
    assert_eq!(
        app.get("/api/v1/auth/me", &cookie).await.status,
        StatusCode::UNAUTHORIZED
    );
}

#[sqlx::test(migrator = "deskclock_api::MIGRATOR")]
async fn protected_endpoints_require_a_session(pool: PgPool) {
    let app = TestApp::new(pool).await;
    for path in [
        "/api/v1/tickets",
        "/api/v1/customers",
        "/api/v1/dashboard",
        "/api/v1/users",
        "/api/v1/settings",
    ] {
        let res = app.request(Method::GET, path, None, None).await;
        assert_eq!(res.status, StatusCode::UNAUTHORIZED, "{path}");
        assert_eq!(res.body["error"]["code"], "unauthenticated");
    }
    let forged = app
        .get("/api/v1/tickets", "deskclock_session=not-a-real-token")
        .await;
    assert_eq!(forged.status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test(migrator = "deskclock_api::MIGRATOR")]
async fn state_changing_requests_need_the_csrf_header(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (_, cookie) = app.admin().await;
    let req = axum::http::Request::builder()
        .method(Method::POST)
        .uri("/api/v1/customers")
        .header("cookie", &cookie)
        .header("content-type", "application/json")
        .body(axum::body::Body::from(
            json!({"name": "X", "email": "x@example.com"}).to_string(),
        ))
        .unwrap();
    let res = app.send(req).await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    assert_eq!(res.body["error"]["code"], "forbidden");
}

#[sqlx::test(migrator = "deskclock_api::MIGRATOR")]
async fn deactivated_users_are_signed_out_and_cannot_sign_in(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (_, admin) = app.admin().await;
    let (ben_id, ben) = app.agent("Ben").await;
    let res = app
        .patch(
            &format!("/api/v1/users/{ben_id}"),
            &admin,
            json!({"active": false}),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.body["active"], false);
    assert_eq!(
        app.get("/api/v1/auth/me", &ben).await.status,
        StatusCode::UNAUTHORIZED
    );
    let again = app
        .request(
            Method::POST,
            "/api/v1/auth/login",
            None,
            Some(json!({"email": "ben@example.com", "password": PASSWORD})),
        )
        .await;
    assert_eq!(again.status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[sqlx::test(migrator = "deskclock_api::MIGRATOR")]
async fn changing_password_keeps_this_session_and_ends_others(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (_, first) = app.agent("Ben").await;
    let second = app.login("ben@example.com").await;

    let bad = app
        .post(
            "/api/v1/auth/password",
            &first,
            json!({"current_password": "wrong", "new_password": "short"}),
        )
        .await;
    assert_eq!(bad.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        bad.body["error"]["fields"]["current_password"],
        "is incorrect"
    );
    assert_eq!(
        bad.body["error"]["fields"]["new_password"],
        "must be at least 10 characters"
    );

    let ok = app
        .post(
            "/api/v1/auth/password",
            &first,
            json!({"current_password": PASSWORD, "new_password": "a-brand-new-password"}),
        )
        .await;
    assert_eq!(ok.status, StatusCode::NO_CONTENT);
    assert_eq!(
        app.get("/api/v1/auth/me", &first).await.status,
        StatusCode::OK
    );
    assert_eq!(
        app.get("/api/v1/auth/me", &second).await.status,
        StatusCode::UNAUTHORIZED
    );
    let login = app
        .request(
            Method::POST,
            "/api/v1/auth/login",
            None,
            Some(json!({"email": "ben@example.com", "password": "a-brand-new-password"})),
        )
        .await;
    assert_eq!(login.status, StatusCode::OK);
}

#[sqlx::test(migrator = "deskclock_api::MIGRATOR")]
async fn only_admins_manage_the_team(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (_, admin) = app.admin().await;
    let (_, agent) = app.agent("Ben").await;
    let new_user = json!({"email": "Chloe@Example.com", "name": "Chloe", "password": "long-enough-pw", "role": "agent"});

    assert_eq!(
        app.post("/api/v1/users", &agent, new_user.clone())
            .await
            .status,
        StatusCode::FORBIDDEN
    );
    let created = app.post("/api/v1/users", &admin, new_user.clone()).await;
    assert_eq!(created.status, StatusCode::CREATED);
    assert_eq!(created.body["email"], "chloe@example.com");
    let dup = app.post("/api/v1/users", &admin, new_user).await;
    assert_eq!(dup.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        dup.body["error"]["fields"]["email"],
        "a team member already uses this email"
    );

    // Everyone can list the team (for the assignee picker).
    let list = app.get("/api/v1/users", &agent).await;
    assert_eq!(list.status, StatusCode::OK);
    assert_eq!(list.body.as_array().unwrap().len(), 3);
}

#[sqlx::test(migrator = "deskclock_api::MIGRATOR")]
async fn the_last_active_admin_cannot_be_removed(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (admin_id, admin) = app.admin().await;
    let res = app
        .patch(
            &format!("/api/v1/users/{admin_id}"),
            &admin,
            json!({"role": "agent"}),
        )
        .await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert_eq!(
        res.body["error"]["message"],
        "The workspace needs at least one active admin"
    );

    let second = app
        .insert_user("second@example.com", "Second Admin", "admin")
        .await;
    let ok = app
        .patch(
            &format!("/api/v1/users/{second}"),
            &admin,
            json!({"role": "agent"}),
        )
        .await;
    assert_eq!(ok.status, StatusCode::OK);
    let self_off = app
        .patch(
            &format!("/api/v1/users/{admin_id}"),
            &admin,
            json!({"active": false}),
        )
        .await;
    assert_eq!(self_off.status, StatusCode::CONFLICT);
}

#[sqlx::test(migrator = "deskclock_api::MIGRATOR")]
async fn admin_password_reset_signs_the_user_out(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (_, admin) = app.admin().await;
    let (ben_id, ben) = app.agent("Ben").await;
    let res = app
        .patch(
            &format!("/api/v1/users/{ben_id}"),
            &admin,
            json!({"password": "reset-by-admin-1"}),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(
        app.get("/api/v1/auth/me", &ben).await.status,
        StatusCode::UNAUTHORIZED
    );
}

#[sqlx::test(migrator = "deskclock_api::MIGRATOR")]
async fn unknown_routes_and_bad_json_get_json_errors(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (_, cookie) = app.admin().await;
    let missing = app.get("/api/v1/nope", &cookie).await;
    assert_eq!(missing.status, StatusCode::NOT_FOUND);
    assert_eq!(missing.body["error"]["code"], "not_found");

    let req = axum::http::Request::builder()
        .method(Method::POST)
        .uri("/api/v1/customers")
        .header("cookie", &cookie)
        .header("x-deskclock-csrf", "1")
        .header("content-type", "application/json")
        .body(axum::body::Body::from("{not json"))
        .unwrap();
    let bad = app.send(req).await;
    assert_eq!(bad.status, StatusCode::BAD_REQUEST);
    assert_eq!(bad.body["error"]["code"], "bad_request");

    let bad_path = app.get("/api/v1/tickets/abc", &cookie).await;
    assert_eq!(bad_path.status, StatusCode::BAD_REQUEST);
}

#[sqlx::test(migrator = "deskclock_api::MIGRATOR")]
async fn session_endpoint_reports_the_user_or_null_without_an_error(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let anon = app
        .request(Method::GET, "/api/v1/auth/session", None, None)
        .await;
    assert_eq!(anon.status, StatusCode::OK);
    assert_eq!(anon.body, json!({"user": null}));
    let (_, cookie) = app.admin().await;
    let signed_in = app.get("/api/v1/auth/session", &cookie).await;
    assert_eq!(signed_in.body["user"]["email"], "admin@example.com");
}
