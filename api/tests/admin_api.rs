//! Settings, customers, canned responses, the OpenAPI document and the seed.

mod common;

use axum::http::{Method, StatusCode};
use common::{TestApp, ts, utc};
use serde_json::json;
use sqlx::PgPool;

fn every_day_nine_to_five() -> serde_json::Value {
    json!({"days": (0..7).map(|d| json!({"weekday": d, "opens": "09:00", "closes": "17:00"})).collect::<Vec<_>>()})
}

#[sqlx::test(migrator = "deskclock_api::MIGRATOR")]
async fn business_hours_round_trip_and_recompute_open_tickets(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (_, admin) = app.admin().await;
    let id = app.ticket(&admin, "normal").await;

    let hours = app.get("/api/v1/settings/business-hours", &admin).await;
    assert_eq!(
        hours.body["days"][0],
        json!({"weekday": 0, "opens": "09:00", "closes": "17:00"})
    );
    assert_eq!(
        hours.body["days"][6],
        json!({"weekday": 6, "opens": null, "closes": null})
    );

    let res = app
        .put(
            "/api/v1/settings/business-hours",
            &admin,
            every_day_nine_to_five(),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.body["days"][6]["opens"], "09:00");
    // Weekends now count: 40h from Tue 10:00 → Tue 7, Wed–Sat 8 each (39), Sunday 27 09:00–10:00.
    let t = app.detail(&admin, id).await;
    assert_eq!(
        ts(&t["ticket"]["resolution"]["due_at"]),
        utc("2026-12-27T10:00:00Z")
    );
}

#[sqlx::test(migrator = "deskclock_api::MIGRATOR")]
async fn business_hours_are_validated_and_admin_only(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (_, admin) = app.admin().await;
    let (_, agent) = app.agent("Ben").await;
    assert_eq!(
        app.put(
            "/api/v1/settings/business-hours",
            &agent,
            every_day_nine_to_five()
        )
        .await
        .status,
        StatusCode::FORBIDDEN
    );

    let closed = json!({"days": [{"weekday": 0, "opens": null, "closes": null}]});
    let res = app
        .put("/api/v1/settings/business-hours", &admin, closed)
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        res.body["error"]["fields"]["days"],
        "open on at least one day of the week"
    );

    let bad = json!({"days": [
        {"weekday": 0, "opens": "17:00", "closes": "09:00"},
        {"weekday": 1, "opens": "9am", "closes": "17:00"},
        {"weekday": 2, "opens": "09:00", "closes": null},
        {"weekday": 2, "opens": "09:00", "closes": "10:00"},
        {"weekday": 9, "opens": "09:00", "closes": "10:00"}
    ]});
    let res = app
        .put("/api/v1/settings/business-hours", &admin, bad)
        .await;
    let f = &res.body["error"]["fields"];
    assert_eq!(f["days[0].closes"], "must be after the opening time");
    assert_eq!(f["days[1].opens"], "must be a time like 09:00");
    assert_eq!(
        f["days[2]"],
        "give both opening and closing times, or neither"
    );
    assert_eq!(f["days[3]"], "each weekday may appear only once");
    assert_eq!(f["days[4]"], "weekday must be 0 (Monday) to 6 (Sunday)");
}

#[sqlx::test(migrator = "deskclock_api::MIGRATOR")]
async fn holidays_push_deadlines_and_are_unique(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (_, admin) = app.admin().await;
    let id = app.ticket(&admin, "normal").await;
    let res = app
        .post(
            "/api/v1/settings/holidays",
            &admin,
            json!({"day": "2026-12-23", "name": "Staff day"}),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED);
    let holiday_id = res.body["id"].as_str().unwrap().to_owned();
    // Tue 7h, Wednesday off, Thursday 09:00–10:00.
    let t = app.detail(&admin, id).await;
    assert_eq!(
        ts(&t["ticket"]["first_response"]["due_at"]),
        utc("2026-12-24T10:00:00Z")
    );

    let dup = app
        .post(
            "/api/v1/settings/holidays",
            &admin,
            json!({"day": "2026-12-23", "name": "Again"}),
        )
        .await;
    assert_eq!(dup.status, StatusCode::CONFLICT);

    let del = app
        .delete(&format!("/api/v1/settings/holidays/{holiday_id}"), &admin)
        .await;
    assert_eq!(del.status, StatusCode::NO_CONTENT);
    let t = app.detail(&admin, id).await;
    assert_eq!(
        ts(&t["ticket"]["first_response"]["due_at"]),
        utc("2026-12-23T10:00:00Z")
    );
    assert_eq!(
        app.delete(&format!("/api/v1/settings/holidays/{holiday_id}"), &admin)
            .await
            .status,
        StatusCode::NOT_FOUND
    );
}

#[sqlx::test(migrator = "deskclock_api::MIGRATOR")]
async fn sla_policies_update_and_validate(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (_, admin) = app.admin().await;
    let id = app.ticket(&admin, "normal").await;
    let list = app.get("/api/v1/settings/sla-policies", &admin).await;
    let order: Vec<&str> = list
        .body
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["priority"].as_str().unwrap())
        .collect();
    assert_eq!(order, ["urgent", "high", "normal", "low"]);

    let res = app
        .put(
            "/api/v1/settings/sla-policies",
            &admin,
            json!([{"priority": "normal", "first_response_minutes": 120, "resolution_minutes": 600, "business_hours_only": true}]),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK);
    let t = app.detail(&admin, id).await;
    assert_eq!(
        ts(&t["ticket"]["first_response"]["due_at"]),
        utc("2026-12-22T12:00:00Z")
    );
    assert_eq!(t["policy"]["first_response_minutes"], 120);

    let bad = app
        .put(
            "/api/v1/settings/sla-policies",
            &admin,
            json!([
                {"priority": "low", "first_response_minutes": 600, "resolution_minutes": 60, "business_hours_only": true},
                {"priority": "low", "first_response_minutes": 0, "resolution_minutes": 60, "business_hours_only": true}
            ]),
        )
        .await;
    assert_eq!(bad.status, StatusCode::UNPROCESSABLE_ENTITY);
    let f = &bad.body["error"]["fields"];
    assert_eq!(
        f["[0].resolution_minutes"],
        "must be at least the first-response target"
    );
    assert_eq!(
        f["[1].first_response_minutes"],
        "must be between 1 and 129600"
    );
    assert_eq!(f["[1].priority"], "each priority may appear only once");
}

#[sqlx::test(migrator = "deskclock_api::MIGRATOR")]
async fn workspace_time_zone_moves_the_business_day(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (_, admin) = app.admin().await;
    let res = app
        .put(
            "/api/v1/settings",
            &admin,
            json!({"name": "Acme Help", "timezone": "America/New_York", "at_risk_percent": 20, "auto_close_days": 3}),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK);
    // 10:00 UTC is 05:00 in New York; 8 business hours = 09:00–17:00 EST = 14:00–22:00 UTC.
    let id = app.ticket(&admin, "normal").await;
    let t = app.detail(&admin, id).await;
    assert_eq!(
        ts(&t["ticket"]["first_response"]["due_at"]),
        utc("2026-12-22T22:00:00Z")
    );
    // At risk with 20% left: after 6.4h → 20:24 UTC.
    assert_eq!(
        ts(&t["ticket"]["first_response"]["at_risk_at"]),
        utc("2026-12-22T20:24:00Z")
    );

    let public = app
        .request(Method::GET, "/api/v1/public/workspace", None, None)
        .await;
    assert_eq!(public.body["name"], "Acme Help");

    let bad = app
        .put("/api/v1/settings", &admin, json!({"name": " ", "timezone": "Mars/Base", "at_risk_percent": 99, "auto_close_days": 0}))
        .await;
    assert_eq!(bad.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(bad.body["error"]["fields"].as_object().unwrap().len(), 4);

    let (_, agent) = app.agent("Ben").await;
    let res = app
        .put(
            "/api/v1/settings",
            &agent,
            json!({"name": "X", "timezone": "UTC", "at_risk_percent": 20, "auto_close_days": 3}),
        )
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    assert_eq!(
        app.get("/api/v1/settings", &agent).await.body["timezone"],
        "America/New_York"
    );
}

#[sqlx::test(migrator = "deskclock_api::MIGRATOR")]
async fn customers_crud_search_and_delete_rules(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (_, admin) = app.admin().await;
    let (_, agent) = app.agent("Ben").await;
    let created = app
        .post(
            "/api/v1/customers",
            &agent,
            json!({"name": "Grace Lim", "email": "Grace@Example.com", "company": " Lumen "}),
        )
        .await;
    assert_eq!(created.status, StatusCode::CREATED);
    assert_eq!(created.body["email"], "grace@example.com");
    assert_eq!(created.body["company"], "Lumen");
    let grace = created.body["id"].as_str().unwrap().to_owned();

    let dup = app
        .post(
            "/api/v1/customers",
            &agent,
            json!({"name": "Other", "email": "grace@example.com"}),
        )
        .await;
    assert_eq!(dup.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        dup.body["error"]["fields"]["email"],
        "another customer already uses this email"
    );

    let invalid = app
        .post(
            "/api/v1/customers",
            &agent,
            json!({"name": "", "email": "x"}),
        )
        .await;
    assert_eq!(
        invalid.body["error"]["fields"].as_object().unwrap().len(),
        2
    );

    let updated = app
        .patch(
            &format!("/api/v1/customers/{grace}"),
            &agent,
            json!({"name": "Grace Lim", "email": "grace@lumen.example", "notes": "VIP"}),
        )
        .await;
    assert_eq!(updated.status, StatusCode::OK);
    assert_eq!(updated.body["notes"], "VIP");
    assert!(updated.body["company"].is_null());

    // A ticket for Grace (looked up by email) makes her undeletable.
    let t = app
        .post(
            "/api/v1/tickets",
            &agent,
            json!({"customer_id": grace, "subject": "Refund please", "message": "Hi"}),
        )
        .await;
    assert_eq!(t.status, StatusCode::CREATED);
    let found = app.get("/api/v1/customers?q=lumen", &agent).await;
    assert_eq!(found.body.as_array().unwrap().len(), 1);
    assert_eq!(found.body[0]["open_tickets"], 1);

    assert_eq!(
        app.delete(&format!("/api/v1/customers/{grace}"), &agent)
            .await
            .status,
        StatusCode::FORBIDDEN
    );
    let res = app
        .delete(&format!("/api/v1/customers/{grace}"), &admin)
        .await;
    assert_eq!(res.status, StatusCode::CONFLICT);

    let lone = app
        .post(
            "/api/v1/customers",
            &agent,
            json!({"name": "No Tickets", "email": "none@example.com"}),
        )
        .await;
    let lone_id = lone.body["id"].as_str().unwrap();
    assert_eq!(
        app.delete(&format!("/api/v1/customers/{lone_id}"), &admin)
            .await
            .status,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        app.get(&format!("/api/v1/customers/{lone_id}"), &admin)
            .await
            .status,
        StatusCode::NOT_FOUND
    );

    let bad_id = app
        .post(
            "/api/v1/tickets",
            &agent,
            json!({"customer_id": uuid::Uuid::new_v4(), "subject": "Hello", "message": "Hi"}),
        )
        .await;
    assert_eq!(bad_id.status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[sqlx::test(migrator = "deskclock_api::MIGRATOR")]
async fn canned_responses_belong_to_their_author(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (_, admin) = app.admin().await;
    let (_, ben) = app.agent("Ben").await;
    let (_, chloe) = app.agent("Chloe").await;
    let res = app
        .post(
            "/api/v1/canned-responses",
            &ben,
            json!({"title": "Refund issued", "body": "Your refund is on its way."}),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED);
    assert_eq!(res.body["created_by_name"], "Ben");
    let id = res.body["id"].as_str().unwrap().to_owned();

    let dup = app
        .post(
            "/api/v1/canned-responses",
            &chloe,
            json!({"title": "refund ISSUED", "body": "x"}),
        )
        .await;
    assert_eq!(dup.status, StatusCode::UNPROCESSABLE_ENTITY);

    let path = format!("/api/v1/canned-responses/{id}");
    assert_eq!(
        app.patch(&path, &chloe, json!({"title": "Mine now", "body": "x"}))
            .await
            .status,
        StatusCode::FORBIDDEN
    );
    let edited = app
        .patch(
            &path,
            &ben,
            json!({"title": "Refund sent", "body": "Done!"}),
        )
        .await;
    assert_eq!(edited.body["title"], "Refund sent");
    assert_eq!(
        app.get("/api/v1/canned-responses", &chloe)
            .await
            .body
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        app.delete(&path, &chloe).await.status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        app.delete(&path, &admin).await.status,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        app.delete(&path, &admin).await.status,
        StatusCode::NOT_FOUND
    );
}

#[sqlx::test(migrator = "deskclock_api::MIGRATOR")]
async fn openapi_document_is_served_and_matches_docs(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let res = app
        .request(Method::GET, "/api/v1/openapi.json", None, None)
        .await;
    assert_eq!(res.status, StatusCode::OK);
    let paths = res.body["paths"].as_object().unwrap();
    for p in [
        "/api/v1/tickets",
        "/api/v1/tickets/{id}",
        "/api/v1/tickets/{id}/status",
        "/api/v1/tickets/{id}/messages",
        "/api/v1/settings/business-hours",
        "/api/v1/public/requests",
    ] {
        assert!(paths.contains_key(p), "{p} missing from OpenAPI");
    }
    let committed =
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../docs/openapi.yaml"))
            .expect("docs/openapi.yaml exists");
    assert_eq!(
        committed,
        deskclock_api::openapi::yaml(),
        "docs/openapi.yaml is stale: run `cargo run -- openapi > ../docs/openapi.yaml`"
    );
}

#[sqlx::test(migrator = "deskclock_api::MIGRATOR")]
async fn seed_loads_a_usable_demo_workspace(pool: PgPool) {
    let summary = deskclock_api::seed::run(&pool, chrono::Utc::now())
        .await
        .unwrap();
    assert!(summary.contains("maya@deskclock.test"));
    let app = TestApp::new(pool.clone()).await;
    let res = app
        .request(
            Method::POST,
            "/api/v1/auth/login",
            None,
            Some(json!({"email": "maya@deskclock.test", "password": deskclock_api::seed::DEMO_PASSWORD})),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK);
    let (tickets,): (i64,) = sqlx::query_as("SELECT count(*) FROM tickets")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(tickets >= 20, "only {tickets} tickets");
    let statuses: Vec<(String,)> = sqlx::query_as("SELECT DISTINCT status FROM tickets ORDER BY 1")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(
        statuses.len(),
        5,
        "every status is represented: {statuses:?}"
    );
    // Running it twice starts from scratch rather than duplicating.
    deskclock_api::seed::run(&pool, chrono::Utc::now())
        .await
        .unwrap();
    let (users,): (i64,) = sqlx::query_as("SELECT count(*) FROM users")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(users, 4);
}
