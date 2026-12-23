//! Demo data: a coffee-subscription shop's support desk in Kuala Lumpur.
//!
//! Everything goes through the service layer with explicit timestamps, so the
//! SLA fields are exactly what real use would have produced. Running the seed
//! **wipes all existing data** first.

use chrono::{DateTime, Datelike, Duration, NaiveDate, Utc};
use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    auth::{self, CurrentUser},
    domain::{Channel, Priority, Role, status::Status},
    services::{
        settings::{self, BusinessDay, BusinessHours, NewHoliday, WorkspaceSettings},
        tickets::{self, NewMessage, NewMessageKind, NewTicket, TicketPatch},
    },
};

pub const DEMO_PASSWORD: &str = "deskclock-demo";

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        // xorshift64*: tiny, deterministic, good enough for demo data.
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

const CUSTOMERS: &[(&str, &str, Option<&str>)] = &[
    ("Nurul Huda", "nurul.huda@example.com", None),
    ("Daniel Tan", "daniel.tan@example.com", Some("Lumen Studio")),
    ("Priya Raman", "priya.raman@example.org", None),
    ("Marcus Lee", "marcus.lee@example.com", None),
    ("Siti Aminah", "siti.aminah@example.net", None),
    ("James O'Connor", "james.oconnor@example.com", None),
    (
        "Mei Ling Wong",
        "meiling.wong@example.org",
        Some("Wong & Partners"),
    ),
    ("Arjun Pillai", "arjun.pillai@example.com", None),
    ("Hannah Schmidt", "hannah.schmidt@example.de", None),
    (
        "Farid Ismail",
        "farid@kedaikopifarid.example",
        Some("Kedai Kopi Farid"),
    ),
    ("Grace Lim", "grace.lim@example.com", None),
    (
        "Omar Haddad",
        "omar.haddad@example.com",
        Some("Haddad Dental"),
    ),
];

/// Subjects, opening messages and closing replies for the historical tickets.
const HISTORY: &[(&str, &str, &str)] = &[
    (
        "Where is my December box?",
        "Tracking hasn't updated in three days. Can you check?",
        "The courier had a sorting delay; it's out for delivery today.",
    ),
    (
        "Grinder burrs feel loose",
        "The burrs on the hand grinder wobble after two weeks of use.",
        "We're sending a replacement burr set, no need to return the old one.",
    ),
    (
        "Upgrade to the 500 g plan",
        "Can I move to the bigger bag from next month?",
        "Done — you'll get 500 g bags from the January shipment.",
    ),
    (
        "Refund for a cancelled order",
        "I cancelled within an hour but was still charged.",
        "The refund has been issued and should show in 3–5 working days.",
    ),
    (
        "Beans arrived stale",
        "The roast date on my bag is almost two months old.",
        "Sorry about that — a fresh bag ships tomorrow at no charge.",
    ),
    (
        "Update my card details",
        "My card expired; where do I change it?",
        "You can change it under Account → Billing; I've sent a secure link too.",
    ),
    (
        "Recommend a filter roast",
        "I switched to a V60. Which blend works best?",
        "Try the Highland Washed — bright and clean on filter.",
    ),
    (
        "Promo code expired early",
        "The WELCOME15 code says expired but it's still November.",
        "I've applied the discount manually to your order.",
    ),
    (
        "Box left in the rain",
        "The box was soaked when I got home.",
        "We've reshipped it with a waterproof liner and flagged the address for the courier.",
    ),
    (
        "Add a second address",
        "Can I send one bag to my office and one home?",
        "Yes — I've split your subscription into two deliveries.",
    ),
    (
        "Cancel my subscription",
        "Moving overseas, please cancel from next month.",
        "Cancelled after the January box. Safe travels!",
    ),
    (
        "Missing tasting notes card",
        "No tasting card in this month's box.",
        "Here's the PDF version; we'll include a card next time.",
    ),
];

const AGENT_FIRST_REPLIES: &[&str] = &[
    "Thanks for getting in touch — I'm looking into this now.",
    "Thanks for the details. Let me check with our warehouse team.",
    "Sorry about the trouble! Could you share your order number so I can find it?",
];

fn hours(h: f64) -> Duration {
    Duration::seconds((h * 3600.0) as i64)
}

async fn create_user(
    pool: &PgPool,
    email: &str,
    name: &str,
    role: Role,
    active: bool,
    hash: &str,
) -> anyhow::Result<CurrentUser> {
    let (id,): (Uuid,) = sqlx::query_as(
        "INSERT INTO users (email, name, password_hash, role, active) VALUES ($1, $2, $3, $4, $5) RETURNING id",
    )
    .bind(email)
    .bind(name)
    .bind(hash)
    .bind(role)
    .bind(active)
    .fetch_one(pool)
    .await?;
    Ok(CurrentUser {
        id,
        email: email.into(),
        name: name.into(),
        role,
    })
}

fn msg(kind: NewMessageKind, body: &str, status: Option<Status>) -> NewMessage {
    NewMessage {
        kind,
        body: body.into(),
        status,
    }
}

/// Wipes the database and loads the demo workspace. Returns a short summary.
pub async fn run(pool: &PgPool, now: DateTime<Utc>) -> anyhow::Result<String> {
    sqlx::query(
        "TRUNCATE ticket_events, ticket_pauses, ticket_messages, tickets, customers, canned_responses,
                  holidays, sessions, users RESTART IDENTITY CASCADE",
    )
    .execute(pool)
    .await?;

    settings::update_settings(
        pool,
        WorkspaceSettings {
            name: "Kopi Kotak Support".into(),
            timezone: "Asia/Kuala_Lumpur".into(),
            at_risk_percent: 25,
            auto_close_days: 7,
        },
        now,
    )
    .await
    .map_err(|e| anyhow::anyhow!("{e}"))?;
    let day = |wd: i16, o: &str, c: &str| BusinessDay {
        weekday: wd,
        opens: Some(o.into()),
        closes: Some(c.into()),
    };
    let closed = |wd: i16| BusinessDay {
        weekday: wd,
        opens: None,
        closes: None,
    };
    settings::put_business_hours(
        pool,
        BusinessHours {
            days: vec![
                day(0, "09:00", "18:00"),
                day(1, "09:00", "18:00"),
                day(2, "09:00", "18:00"),
                day(3, "09:00", "18:00"),
                day(4, "09:00", "18:00"),
                day(5, "10:00", "14:00"),
                closed(6),
            ],
        },
        now,
    )
    .await
    .map_err(|e| anyhow::anyhow!("{e}"))?;
    for (d, name) in [
        (NaiveDate::from_ymd_opt(2026, 12, 25), "Christmas Day"),
        (NaiveDate::from_ymd_opt(2027, 1, 1), "New Year's Day"),
        (NaiveDate::from_ymd_opt(2027, 1, 15), "Team offsite"),
    ] {
        settings::add_holiday(
            pool,
            NewHoliday {
                day: d.expect("valid date"),
                name: name.into(),
            },
            now,
        )
        .await
        .map_err(|e| anyhow::anyhow!("{e}"))?;
    }

    let hash = auth::hash_password(DEMO_PASSWORD)?;
    let maya = create_user(
        pool,
        "maya@deskclock.test",
        "Maya Rahman",
        Role::Admin,
        true,
        &hash,
    )
    .await?;
    let aisyah = create_user(
        pool,
        "aisyah@deskclock.test",
        "Aisyah Karim",
        Role::Agent,
        true,
        &hash,
    )
    .await?;
    let ben = create_user(
        pool,
        "ben@deskclock.test",
        "Ben Ong",
        Role::Agent,
        true,
        &hash,
    )
    .await?;
    create_user(
        pool,
        "tom@deskclock.test",
        "Tom Fletcher",
        Role::Agent,
        false,
        &hash,
    )
    .await?;
    let agents = [&maya, &aisyah, &ben];

    let mut customer_ids = Vec::new();
    for (name, email, company) in CUSTOMERS {
        let (id,): (Uuid,) = sqlx::query_as(
            "INSERT INTO customers (name, email, company) VALUES ($1, $2, $3) RETURNING id",
        )
        .bind(name)
        .bind(email)
        .bind(company)
        .fetch_one(pool)
        .await?;
        customer_ids.push(id);
    }

    for (title, body, author) in [
        (
            "Ask for order number",
            "Could you share your order number (it starts with KK-)? Then I can look it up straight away.",
            &aisyah,
        ),
        (
            "Refund issued",
            "I've issued a full refund to your original payment method. Banks usually take 3–5 working days to show it.",
            &maya,
        ),
        (
            "Courier delay",
            "Our courier is running a day or two behind this week. Your box is on its way and tracking will update soon.",
            &ben,
        ),
        (
            "Closing after no reply",
            "I haven't heard back, so I'll mark this as solved. Just reply to this message if you still need help.",
            &maya,
        ),
    ] {
        sqlx::query("INSERT INTO canned_responses (title, body, created_by) VALUES ($1, $2, $3)")
            .bind(title)
            .bind(body)
            .bind(author.id)
            .execute(pool)
            .await?;
    }

    let mut rng = Rng(0x0dd5_eed5_c0ff_ee42);
    let err = |e: crate::error::AppError| anyhow::anyhow!("{e}");

    // --- History: tickets from the last three weeks, mostly resolved. ---------------------
    let history_count = 30;
    for i in 0..history_count {
        let (subject, opening, closing) = HISTORY[i % HISTORY.len()];
        // Spread over the last three weeks, during Kuala Lumpur office hours (09:00 = 01:00 UTC).
        let date = (now - Duration::days(21) + Duration::hours(i as i64 * 15)).date_naive();
        if date.weekday() == chrono::Weekday::Sun {
            continue;
        }
        let office_open = date.and_hms_opt(1, 0, 0).expect("valid time").and_utc();
        let created = office_open + Duration::minutes(rng.below(8 * 60) as i64);
        if created > now - Duration::days(2) {
            break;
        }
        let priority = [
            Priority::Normal,
            Priority::Normal,
            Priority::Low,
            Priority::High,
            Priority::Normal,
            Priority::Urgent,
            Priority::Low,
            Priority::High,
        ][rng.below(8) as usize];
        let channel =
            [Channel::Web, Channel::Email, Channel::Web, Channel::Phone][rng.below(4) as usize];
        let customer = customer_ids[rng.below(customer_ids.len() as u64) as usize];
        let agent = agents[rng.below(3) as usize];
        let id = tickets::create(
            pool,
            None,
            NewTicket {
                customer_id: Some(customer),
                customer_email: None,
                customer_name: None,
                subject: subject.into(),
                message: opening.into(),
                priority: Some(priority),
                channel: Some(channel),
                assignee_id: None,
            },
            created,
        )
        .await
        .map_err(err)?;
        // Most first replies land within an hour or two; every fifth is slow.
        let first_reply = if i % 5 == 3 {
            hours(30.0 + rng.below(50) as f64)
        } else {
            hours(0.2 + rng.below(20) as f64 / 10.0)
        };
        let mut t = created + first_reply;
        if t >= now - hours(0.5) {
            continue;
        }
        let ask = AGENT_FIRST_REPLIES[rng.below(AGENT_FIRST_REPLIES.len() as u64) as usize];
        let waits = i % 3 == 0;
        tickets::add_message(
            pool,
            agent,
            id,
            msg(NewMessageKind::Reply, ask, waits.then_some(Status::Pending)),
            t,
        )
        .await
        .map_err(err)?;
        if waits {
            t += hours(3.0 + rng.below(40) as f64);
            if t >= now - hours(0.5) {
                continue;
            }
            tickets::add_message(
                pool,
                agent,
                id,
                msg(
                    NewMessageKind::Customer,
                    "Here you go — order KK-20431.",
                    None,
                ),
                t,
            )
            .await
            .map_err(err)?;
        }
        if i % 4 == 1 {
            t += hours(0.5);
            tickets::add_message(
                pool,
                agent,
                id,
                msg(
                    NewMessageKind::Note,
                    "Checked with the warehouse: stock is fine.",
                    None,
                ),
                t,
            )
            .await
            .map_err(err)?;
        }
        t += hours(2.0 + rng.below(if i % 6 == 2 { 90 } else { 24 }) as f64);
        if t < now - hours(1.0) {
            tickets::add_message(
                pool,
                agent,
                id,
                msg(NewMessageKind::Reply, closing, Some(Status::Resolved)),
                t,
            )
            .await
            .map_err(err)?;
        }
    }

    // --- The current queue: tickets in every state, so each screen has something to show. ---
    struct Live {
        subject: &'static str,
        message: &'static str,
        customer: usize,
        priority: Priority,
        channel: Channel,
        hours_ago: f64,
    }
    let live = |subject, message, customer, priority, channel, hours_ago| Live {
        subject,
        message,
        customer,
        priority,
        channel,
        hours_ago,
    };
    let open_ticket = |l: Live| {
        let customer = customer_ids[l.customer];
        async move {
            tickets::create(
                pool,
                None,
                NewTicket {
                    customer_id: Some(customer),
                    customer_email: None,
                    customer_name: None,
                    subject: l.subject.into(),
                    message: l.message.into(),
                    priority: Some(l.priority),
                    channel: Some(l.channel),
                    assignee_id: None,
                },
                now - hours(l.hours_ago),
            )
            .await
        }
    };

    // Urgent and unanswered for three hours: first response breached.
    let a = open_ticket(live(
        "Checkout shows error 500 for some cards",
        "Customers in our office can't pay — the checkout page says 'Error 500' after entering a Visa card.",
        1, Priority::Urgent, Channel::Email, 3.0,
    )).await.map_err(err)?;
    tickets::update(
        pool,
        &maya,
        a,
        TicketPatch {
            assignee_id: Some(Some(ben.id)),
            ..Default::default()
        },
        now - hours(2.5),
    )
    .await
    .map_err(err)?;
    tickets::add_message(
        pool,
        &ben,
        a,
        msg(
            NewMessageKind::Note,
            "Payment gateway logs show 3DS timeouts since 09:00. Raised with the provider.",
            None,
        ),
        now - hours(2.0),
    )
    .await
    .map_err(err)?;

    // Urgent, 50 minutes old, unassigned: at risk.
    open_ticket(live(
        "Espresso machine leaking from the group head",
        "Water is dripping from the group head on the machine we bought last month. Should I stop using it?",
        11, Priority::Urgent, Channel::Phone, 50.0 / 60.0,
    )).await.map_err(err)?;

    // High, waited on the customer, customer replied: open again with the clock running.
    let c = open_ticket(live(
        "Subscription charged twice this month",
        "I see two charges of RM89 on 1 December for my subscription.",
        0,
        Priority::High,
        Channel::Web,
        26.0,
    ))
    .await
    .map_err(err)?;
    tickets::add_message(pool, &aisyah, c, msg(NewMessageKind::Reply, "Sorry about that! Could you send the last four digits of the card so I can match the charges?", Some(Status::Pending)), now - hours(25.5)).await.map_err(err)?;
    tickets::add_message(
        pool,
        &aisyah,
        c,
        msg(NewMessageKind::Customer, "It's the card ending 4421.", None),
        now - hours(20.0),
    )
    .await
    .map_err(err)?;

    // New and unassigned.
    open_ticket(live(
        "Courier marked delivered but nothing arrived",
        "Tracking says delivered at 2:14 pm but there's no box at my door or with the guard.",
        3,
        Priority::High,
        Channel::Web,
        2.0,
    ))
    .await
    .map_err(err)?;
    open_ticket(live(
        "Change delivery address for January boxes",
        "We're moving on 5 January. Please send the January box to the new address in Bangsar.",
        4,
        Priority::Low,
        Channel::Web,
        20.0 / 60.0,
    ))
    .await
    .map_err(err)?;

    // Waiting on the customer.
    let f = open_ticket(live(
        "Wrong roast in my December box",
        "I ordered the dark roast but got the light Ethiopian.",
        2,
        Priority::Normal,
        Channel::Web,
        30.0,
    ))
    .await
    .map_err(err)?;
    tickets::add_message(pool, &ben, f, msg(NewMessageKind::Reply, "Sorry for the mix-up! Could you send a photo of the bag label? I'll ship the right one straight away.", Some(Status::Pending)), now - hours(29.0)).await.map_err(err)?;

    // Recently resolved.
    let g = open_ticket(live(
        "Can't log in — reset link expired",
        "Every password reset link says it has expired.",
        5,
        Priority::Normal,
        Channel::Web,
        28.0,
    ))
    .await
    .map_err(err)?;
    tickets::add_message(
        pool,
        &maya,
        g,
        msg(
            NewMessageKind::Reply,
            "The links last 30 minutes; I've sent a fresh one. Let me know if it works.",
            Some(Status::Resolved),
        ),
        now - hours(26.0),
    )
    .await
    .map_err(err)?;

    // Open wholesale enquiry with internal notes.
    let h = open_ticket(live(
        "Wholesale order for our café (20 kg/month)",
        "We're opening a second outlet and want 20 kg a month of the house blend. What are your wholesale prices?",
        9, Priority::Normal, Channel::Email, 5.0,
    )).await.map_err(err)?;
    tickets::add_message(
        pool,
        &maya,
        h,
        msg(
            NewMessageKind::Reply,
            "Thanks Farid! I'm preparing a quote and will send it today.",
            None,
        ),
        now - hours(4.5),
    )
    .await
    .map_err(err)?;
    tickets::add_message(
        pool,
        &maya,
        h,
        msg(
            NewMessageKind::Note,
            "Check roasting capacity for January before quoting.",
            None,
        ),
        now - hours(4.4),
    )
    .await
    .map_err(err)?;

    // An older open ticket that has run past its resolution target.
    let i = open_ticket(live(
        "Gift subscription email never arrived",
        "I bought a 3-month gift for my sister but she never got the email with the code.",
        6,
        Priority::Normal,
        Channel::Web,
        24.0 * 6.0,
    ))
    .await
    .map_err(err)?;
    tickets::add_message(
        pool,
        &ben,
        i,
        msg(
            NewMessageKind::Reply,
            "Thanks — I'm checking the email logs for the gift code.",
            None,
        ),
        now - hours(24.0 * 6.0 - 1.0),
    )
    .await
    .map_err(err)?;

    // A phone ticket logged by an agent for themselves.
    let j = tickets::create(
        pool,
        Some(&aisyah),
        NewTicket {
            customer_id: Some(customer_ids[7]),
            customer_email: None,
            customer_name: None,
            subject: "Card declined but the bank says it's fine".into(),
            message: "Customer called: their Mastercard is declined at renewal; the bank sees no attempt.".into(),
            priority: Some(Priority::High),
            channel: Some(Channel::Phone),
            assignee_id: Some(aisyah.id),
        },
        now - hours(3.0),
    )
    .await
    .map_err(err)?;
    let _ = j;

    let closed = tickets::close_stale_resolved(pool, now)
        .await
        .map_err(err)?;
    let (count,): (i64,) = sqlx::query_as("SELECT count(*) FROM tickets")
        .fetch_one(pool)
        .await?;
    Ok(format!(
        "Seeded {count} tickets ({closed} auto-closed), {} customers and 4 team members. \
         Sign in as maya@deskclock.test (admin), aisyah@deskclock.test or ben@deskclock.test \
         with password {DEMO_PASSWORD}.",
        CUSTOMERS.len()
    ))
}
