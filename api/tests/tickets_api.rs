//! The ticket lifecycle and its SLA clocks, end to end against PostgreSQL.
//!
//! Default calendar: Monday–Friday 09:00–17:00 UTC, no holidays.
//! Default policies: urgent 60/480 min 24/7; high 120/960; normal 480/2400; low 1440/4800.
//! Every test starts on Tuesday 22 December 2026 at 10:00 UTC.

mod common;

use axum::http::{Method, StatusCode};
use chrono::Duration;
use common::{TestApp, ts, utc};
use deskclock_api::config::Config;
use serde_json::json;
use sqlx::PgPool;

#[sqlx::test(migrator = "deskclock_api::MIGRATOR")]
async fn public_request_creates_customer_and_ticket_with_business_hour_deadlines(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let res = app
        .request(
            Method::POST,
            "/api/v1/public/requests",
            None,
            Some(json!({
                "name": "Casey Customer",
                "email": "Casey@Example.org",
                "subject": "My grinder is squeaking",
                "message": "It squeaks on every turn."
            })),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED);
    let id = res.body["ticket_id"].as_i64().unwrap();
    assert_eq!(id, 1001);

    let (_, cookie) = app.admin().await;
    let d = app.detail(&cookie, id).await;
    let t = &d["ticket"];
    assert_eq!(t["status"], "new");
    assert_eq!(t["priority"], "normal");
    assert_eq!(t["channel"], "web");
    assert_eq!(t["customer"]["email"], "casey@example.org");
    // 8 business hours: Tue 10:00–17:00 (7h) + Wed 09:00–10:00.
    assert_eq!(
        ts(&t["first_response"]["due_at"]),
        utc("2026-12-23T10:00:00Z")
    );
    // At risk with 25% (2h) left: Tue 16:00.
    assert_eq!(
        ts(&t["first_response"]["at_risk_at"]),
        utc("2026-12-22T16:00:00Z")
    );
    // 40 business hours: Tue 7 + Wed/Thu/Fri/Mon 8 each = 39, then Tue 29 09:00–10:00.
    assert_eq!(ts(&t["resolution"]["due_at"]), utc("2026-12-29T10:00:00Z"));
    assert_eq!(t["first_response"]["state"], "on_track");
    assert_eq!(d["minutes_left"]["first_response"], 480);
    assert_eq!(d["messages"][0]["author_type"], "customer");
    assert_eq!(d["events"][0]["kind"], "created");
}

#[sqlx::test(migrator = "deskclock_api::MIGRATOR")]
async fn public_request_validates_every_field_and_can_be_disabled(pool: PgPool) {
    let app = TestApp::new(pool.clone()).await;
    let res = app
        .request(
            Method::POST,
            "/api/v1/public/requests",
            None,
            Some(json!({"name": "", "email": "nope", "subject": "x", "message": " "})),
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    let fields = res.body["error"]["fields"].as_object().unwrap();
    for f in ["name", "email", "subject", "message"] {
        assert!(fields.contains_key(f), "{f}");
    }

    let closed = TestApp::with_config(
        pool,
        Config {
            public_intake: false,
            ..Config::for_tests()
        },
    )
    .await;
    let res = closed
        .request(
            Method::POST,
            "/api/v1/public/requests",
            None,
            Some(json!({"name": "A", "email": "a@b.co", "subject": "Hello", "message": "Hi"})),
        )
        .await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);
    let info = closed
        .request(Method::GET, "/api/v1/public/workspace", None, None)
        .await;
    assert_eq!(info.body["intake_enabled"], false);
}

#[sqlx::test(migrator = "deskclock_api::MIGRATOR")]
async fn first_public_reply_opens_assigns_and_meets_the_first_response_target(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (ben_id, ben) = app.agent("Ben").await;
    let id = app.ticket(&ben, "normal").await;
    app.advance(Duration::minutes(30));
    let res = app
        .post(
            &format!("/api/v1/tickets/{id}/messages"),
            &ben,
            json!({"kind": "reply", "body": "On it!"}),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED);
    let t = &res.body["ticket"];
    assert_eq!(t["status"], "open");
    assert_eq!(t["assignee"]["id"], ben_id.as_str());
    assert_eq!(t["first_response"]["state"], "met");
    assert_eq!(t["first_response"]["minutes_used"], 30);
    let kinds: Vec<&str> = res.body["events"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["kind"].as_str().unwrap())
        .collect();
    assert_eq!(kinds, ["created", "assigned", "status_changed"]);
}

#[sqlx::test(migrator = "deskclock_api::MIGRATOR")]
async fn a_late_first_reply_is_recorded_as_missed(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (_, ben) = app.agent("Ben").await;
    let id = app.ticket(&ben, "normal").await;
    // Wednesday 11:00: 7h on Tuesday + 2h on Wednesday = 540 business minutes.
    app.advance(Duration::hours(25));
    let before = app.detail(&ben, id).await;
    assert_eq!(before["ticket"]["first_response"]["state"], "breached");
    let res = app
        .post(
            &format!("/api/v1/tickets/{id}/messages"),
            &ben,
            json!({"kind": "reply", "body": "Sorry for the wait."}),
        )
        .await;
    let fr = &res.body["ticket"]["first_response"];
    assert_eq!(fr["state"], "missed");
    assert_eq!(fr["minutes_used"], 540);
}

#[sqlx::test(migrator = "deskclock_api::MIGRATOR")]
async fn internal_notes_do_not_count_as_a_first_response(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (_, ben) = app.agent("Ben").await;
    let id = app.ticket(&ben, "normal").await;
    let res = app
        .post(
            &format!("/api/v1/tickets/{id}/messages"),
            &ben,
            json!({"kind": "note", "body": "Checking stock."}),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED);
    let t = &res.body["ticket"];
    assert_eq!(t["status"], "new");
    assert_eq!(t["first_response"]["state"], "on_track");
    assert!(t["assignee"].is_null());
    assert_eq!(res.body["messages"][1]["internal"], true);
}

#[sqlx::test(migrator = "deskclock_api::MIGRATOR")]
async fn waiting_on_the_customer_pauses_the_resolution_clock(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (_, ben) = app.agent("Ben").await;
    let id = app.ticket(&ben, "high").await;
    // 16h resolution target. Reply after 1h and wait on the customer.
    app.advance(Duration::hours(1));
    let res = app
        .post(
            &format!("/api/v1/tickets/{id}/messages"),
            &ben,
            json!({"kind": "reply", "body": "Could you send a photo?", "status": "pending"}),
        )
        .await;
    let t = &res.body["ticket"];
    assert_eq!(t["status"], "pending");
    assert_eq!(t["resolution"]["state"], "paused");
    assert!(t["resolution"]["due_at"].is_null());

    // Two days later (Thursday 11:00) the customer answers and the clock resumes.
    app.advance(Duration::days(2));
    let res = app
        .post(
            &format!("/api/v1/tickets/{id}/messages"),
            &ben,
            json!({"kind": "customer", "body": "Photo attached."}),
        )
        .await;
    let t = &res.body["ticket"];
    assert_eq!(t["status"], "open");
    // 15h left: Thu 11–17 (6h) + Fri (8h) + Mon 09:00–10:00.
    assert_eq!(ts(&t["resolution"]["due_at"]), utc("2026-12-28T10:00:00Z"));
    assert_eq!(res.body["messages"][2]["author_type"], "customer");
    assert!(res.body["messages"][2]["author"].is_null());
}

#[sqlx::test(migrator = "deskclock_api::MIGRATOR")]
async fn resolved_tickets_reopen_on_customer_reply_and_closed_is_final(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (_, ben) = app.agent("Ben").await;
    let id = app.ticket(&ben, "normal").await;
    app.advance(Duration::hours(1));
    let res = app
        .post(
            &format!("/api/v1/tickets/{id}/messages"),
            &ben,
            json!({"kind": "reply", "body": "Replacement shipped.", "status": "resolved"}),
        )
        .await;
    let t = &res.body["ticket"];
    assert_eq!(t["status"], "resolved");
    assert_eq!(t["resolution"]["state"], "met");
    assert_eq!(t["resolution"]["minutes_used"], 60);
    assert_eq!(res.body["allowed_statuses"], json!(["open", "closed"]));

    // A day later the customer writes back: reopened, and the resolved day didn't count.
    app.advance(Duration::days(1));
    let res = app
        .post(
            &format!("/api/v1/tickets/{id}/messages"),
            &ben,
            json!({"kind": "customer", "body": "Still broken."}),
        )
        .await;
    let t = &res.body["ticket"];
    assert_eq!(t["status"], "open");
    assert!(t["resolved_at"].is_null());
    // 39h left from Wed 11:00 → Wednesday 30 December 10:00.
    assert_eq!(ts(&t["resolution"]["due_at"]), utc("2026-12-30T10:00:00Z"));

    let res = app
        .post(
            &format!("/api/v1/tickets/{id}/status"),
            &ben,
            json!({"status": "closed"}),
        )
        .await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert_eq!(res.body["error"]["code"], "invalid_transition");

    app.post(
        &format!("/api/v1/tickets/{id}/status"),
        &ben,
        json!({"status": "resolved"}),
    )
    .await;
    let res = app
        .post(
            &format!("/api/v1/tickets/{id}/status"),
            &ben,
            json!({"status": "closed"}),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.body["ticket"]["status"], "closed");
    assert_eq!(res.body["allowed_statuses"], json!([]));

    let msg = app
        .post(
            &format!("/api/v1/tickets/{id}/messages"),
            &ben,
            json!({"kind": "customer", "body": "Hello?"}),
        )
        .await;
    assert_eq!(msg.status, StatusCode::CONFLICT);
    let patch = app
        .patch(
            &format!("/api/v1/tickets/{id}"),
            &ben,
            json!({"priority": "high"}),
        )
        .await;
    assert_eq!(patch.status, StatusCode::CONFLICT);
}

#[sqlx::test(migrator = "deskclock_api::MIGRATOR")]
async fn resolving_without_a_reply_completes_the_first_response_too(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (_, ben) = app.agent("Ben").await;
    let id = app.ticket(&ben, "low").await;
    app.advance(Duration::minutes(10));
    let res = app
        .post(
            &format!("/api/v1/tickets/{id}/status"),
            &ben,
            json!({"status": "resolved"}),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK);
    let t = &res.body["ticket"];
    assert_eq!(t["first_response"]["state"], "met");
    assert_eq!(t["first_response"]["minutes_used"], 10);
}

#[sqlx::test(migrator = "deskclock_api::MIGRATOR")]
async fn queues_filter_at_risk_and_breached_tickets(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (_, ben) = app.agent("Ben").await;
    let urgent = app.ticket(&ben, "urgent").await; // 60 min first response, 24/7
    let _calm = app.ticket(&ben, "low").await;

    let ids = |body: &serde_json::Value| -> Vec<i64> {
        body["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["id"].as_i64().unwrap())
            .collect()
    };
    app.advance(Duration::minutes(50));
    let at_risk = app.get("/api/v1/tickets?sla=at_risk", &ben).await;
    assert_eq!(ids(&at_risk.body), [urgent]);
    assert_eq!(
        at_risk.body["items"][0]["first_response"]["state"],
        "at_risk"
    );
    assert_eq!(
        ids(&app.get("/api/v1/tickets?sla=breached", &ben).await.body),
        Vec::<i64>::new()
    );

    app.advance(Duration::minutes(15));
    assert_eq!(
        ids(&app.get("/api/v1/tickets?sla=breached", &ben).await.body),
        [urgent]
    );
    assert_eq!(
        ids(&app.get("/api/v1/tickets?sla=at_risk", &ben).await.body),
        Vec::<i64>::new()
    );

    let dash = app.get("/api/v1/dashboard", &ben).await;
    assert_eq!(dash.body["breached"], 1);
    assert_eq!(dash.body["unassigned"], 2);
    assert_eq!(dash.body["counts"]["new"], 2);
    assert_eq!(dash.body["breached_tickets"][0]["id"], urgent);
}

#[sqlx::test(migrator = "deskclock_api::MIGRATOR")]
async fn agents_take_unassigned_tickets_but_only_admins_reassign_others(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (_, admin) = app.admin().await;
    let (ben_id, ben) = app.agent("Ben").await;
    let (chloe_id, chloe) = app.agent("Chloe").await;
    let id = app.ticket(&ben, "normal").await;
    let path = format!("/api/v1/tickets/{id}");

    // Ben can't give an unassigned ticket to Chloe, but can take it himself.
    assert_eq!(
        app.patch(&path, &ben, json!({"assignee_id": chloe_id}))
            .await
            .status,
        StatusCode::FORBIDDEN
    );
    let took = app.patch(&path, &ben, json!({"assignee_id": ben_id})).await;
    assert_eq!(took.status, StatusCode::OK);
    assert_eq!(took.body["ticket"]["assignee"]["name"], "Ben");

    // Chloe can't take Ben's ticket; an admin can move it.
    assert_eq!(
        app.patch(&path, &chloe, json!({"assignee_id": chloe_id}))
            .await
            .status,
        StatusCode::FORBIDDEN
    );
    let moved = app
        .patch(&path, &admin, json!({"assignee_id": chloe_id}))
        .await;
    assert_eq!(moved.body["ticket"]["assignee"]["name"], "Chloe");
    // Chloe can hand it back to the pool.
    let dropped = app.patch(&path, &chloe, json!({"assignee_id": null})).await;
    assert!(dropped.body["ticket"]["assignee"].is_null());
    let last = dropped.body["events"]
        .as_array()
        .unwrap()
        .last()
        .unwrap()
        .clone();
    assert_eq!(last["kind"], "assigned");
    assert_eq!(last["from_value"], "Chloe");
    assert!(last["to_value"].is_null());

    // Inactive users can't be assigned.
    sqlx::query("UPDATE users SET active = false WHERE id = $1::uuid")
        .bind(&chloe_id)
        .execute(&app.pool)
        .await
        .unwrap();
    let res = app
        .patch(&path, &admin, json!({"assignee_id": chloe_id}))
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        res.body["error"]["fields"]["assignee_id"],
        "must be an active team member"
    );
}

#[sqlx::test(migrator = "deskclock_api::MIGRATOR")]
async fn changing_priority_recomputes_deadlines_and_is_logged(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (_, ben) = app.agent("Ben").await;
    let id = app.ticket(&ben, "normal").await;
    let res = app
        .patch(
            &format!("/api/v1/tickets/{id}"),
            &ben,
            json!({"priority": "urgent", "subject": "Leaking machine"}),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK);
    let t = &res.body["ticket"];
    assert_eq!(t["subject"], "Leaking machine");
    assert_eq!(
        ts(&t["first_response"]["due_at"]),
        utc("2026-12-22T11:00:00Z")
    );
    assert_eq!(ts(&t["resolution"]["due_at"]), utc("2026-12-22T18:00:00Z"));
    assert_eq!(res.body["policy"]["business_hours_only"], false);
    let kinds: Vec<&str> = res.body["events"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["kind"].as_str().unwrap())
        .collect();
    assert_eq!(kinds, ["created", "subject_changed", "priority_changed"]);

    let bad = app
        .patch(
            &format!("/api/v1/tickets/{id}"),
            &ben,
            json!({"subject": "no"}),
        )
        .await;
    assert_eq!(bad.status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[sqlx::test(migrator = "deskclock_api::MIGRATOR")]
async fn agents_can_create_tickets_only_for_themselves(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (ben_id, ben) = app.agent("Ben").await;
    let (chloe_id, _) = app.agent("Chloe").await;
    let body = |assignee: &str| {
        json!({"customer_email": "a@example.com", "subject": "Phone call", "message": "Called about refund.",
               "channel": "phone", "assignee_id": assignee})
    };
    assert_eq!(
        app.post("/api/v1/tickets", &ben, body(&chloe_id))
            .await
            .status,
        StatusCode::FORBIDDEN
    );
    let ok = app.post("/api/v1/tickets", &ben, body(&ben_id)).await;
    assert_eq!(ok.status, StatusCode::CREATED);
    assert_eq!(ok.body["ticket"]["customer"]["name"], "a");
    let missing = app
        .post(
            "/api/v1/tickets",
            &ben,
            json!({"subject": "Hi there", "message": "x"}),
        )
        .await;
    assert_eq!(missing.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(missing.body["error"]["fields"]["customer_email"].is_string());
}

#[sqlx::test(migrator = "deskclock_api::MIGRATOR")]
async fn ticket_list_searches_filters_sorts_and_paginates(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (_, ben) = app.agent("Ben").await;
    let mut ids = Vec::new();
    for i in 0..5 {
        ids.push(
            app.ticket(&ben, if i % 2 == 0 { "low" } else { "high" })
                .await,
        );
        app.advance(Duration::minutes(1));
    }
    app.post(
        &format!("/api/v1/tickets/{}/status", ids[0]),
        &ben,
        json!({"status": "resolved"}),
    )
    .await;
    app.post(
        &format!("/api/v1/tickets/{}/status", ids[0]),
        &ben,
        json!({"status": "closed"}),
    )
    .await;

    let page = app
        .get("/api/v1/tickets?per_page=2&page=2&sort=created", &ben)
        .await;
    assert_eq!(page.body["total"], 4); // closed tickets are hidden by default
    let got: Vec<i64> = page.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["id"].as_i64().unwrap())
        .collect();
    assert_eq!(got, [ids[2], ids[1]]);

    assert_eq!(
        app.get("/api/v1/tickets?status=all", &ben).await.body["total"],
        5
    );
    assert_eq!(
        app.get("/api/v1/tickets?status=closed", &ben).await.body["total"],
        1
    );
    assert_eq!(
        app.get("/api/v1/tickets?priority=high", &ben).await.body["total"],
        2
    );
    assert_eq!(
        app.get(&format!("/api/v1/tickets?q=%23{}", ids[3]), &ben)
            .await
            .body["total"],
        1
    );
    assert_eq!(
        app.get("/api/v1/tickets?q=CASEY", &ben).await.body["total"],
        4
    );
    assert_eq!(
        app.get("/api/v1/tickets?q=100%25", &ben).await.body["total"],
        0
    );
    assert_eq!(
        app.get("/api/v1/tickets?assignee=me", &ben).await.body["total"],
        0
    );
    assert_eq!(
        app.get("/api/v1/tickets?assignee=unassigned", &ben)
            .await
            .body["total"],
        4
    );
    assert_eq!(
        app.get("/api/v1/tickets?assignee=bogus", &ben).await.status,
        StatusCode::BAD_REQUEST
    );

    // Default sort: soonest deadline first — the high tickets (2h target) lead.
    let due = app.get("/api/v1/tickets", &ben).await;
    assert_eq!(due.body["items"][0]["priority"], "high");
}

#[sqlx::test(migrator = "deskclock_api::MIGRATOR")]
async fn auto_close_closes_tickets_resolved_long_enough_ago(pool: PgPool) {
    let app = TestApp::new(pool.clone()).await;
    let (_, ben) = app.agent("Ben").await;
    let old = app.ticket(&ben, "normal").await;
    app.post(
        &format!("/api/v1/tickets/{old}/status"),
        &ben,
        json!({"status": "resolved"}),
    )
    .await;
    app.advance(Duration::days(6));
    let recent = app.ticket(&ben, "normal").await;
    app.post(
        &format!("/api/v1/tickets/{recent}/status"),
        &ben,
        json!({"status": "resolved"}),
    )
    .await;
    app.advance(Duration::days(1) + Duration::minutes(1));

    let closed = deskclock_api::services::tickets::close_stale_resolved(&pool, app.now())
        .await
        .unwrap();
    assert_eq!(closed, 1);
    let d = app.detail(&ben, old).await;
    assert_eq!(d["ticket"]["status"], "closed");
    let last = d["events"].as_array().unwrap().last().unwrap().clone();
    assert!(last["actor"].is_null());
    assert_eq!(
        app.detail(&ben, recent).await["ticket"]["status"],
        "resolved"
    );
}

#[sqlx::test(migrator = "deskclock_api::MIGRATOR")]
async fn sla_report_counts_met_and_missed_targets(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (_, ben) = app.agent("Ben").await;
    let quick = app.ticket(&ben, "urgent").await;
    let slow = app.ticket(&ben, "urgent").await;
    app.advance(Duration::minutes(20));
    app.post(
        &format!("/api/v1/tickets/{quick}/messages"),
        &ben,
        json!({"kind": "reply", "body": "Fixed", "status": "resolved"}),
    )
    .await;
    app.advance(Duration::minutes(70));
    app.post(
        &format!("/api/v1/tickets/{slow}/messages"),
        &ben,
        json!({"kind": "reply", "body": "Looking"}),
    )
    .await;

    let r = app.get("/api/v1/reports/sla?days=7", &ben).await;
    assert_eq!(r.status, StatusCode::OK);
    let s = &r.body["summary"];
    assert_eq!(s["first_response_total"], 2);
    assert_eq!(s["first_response_met"], 1);
    assert_eq!(s["resolution_total"], 1);
    assert_eq!(s["resolution_met"], 1);
    assert_eq!(s["median_first_response_minutes"], 55.0);
    let urgent = r.body["by_priority"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["priority"] == "urgent")
        .unwrap()
        .clone();
    assert_eq!(urgent["first_response_total"], 2);
    assert_eq!(r.body["by_agent"][0]["agent"]["name"], "Ben");
    assert_eq!(r.body["daily"].as_array().unwrap().len(), 7);
    assert_eq!(r.body["daily"][6]["created"], 2);

    let dash = app.get("/api/v1/dashboard", &ben).await;
    assert_eq!(dash.body["compliance_30d"]["first_response_met"], 1);
    assert_eq!(dash.body["mine"], 1);
}

#[sqlx::test(migrator = "deskclock_api::MIGRATOR")]
async fn unknown_ticket_is_404(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (_, ben) = app.agent("Ben").await;
    let res = app.get("/api/v1/tickets/999999", &ben).await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);
    assert_eq!(res.body["error"]["message"], "Ticket not found");
    let res = app
        .post(
            "/api/v1/tickets/999999/status",
            &ben,
            json!({"status": "open"}),
        )
        .await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);
}
