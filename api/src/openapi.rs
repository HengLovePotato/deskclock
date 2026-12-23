//! The OpenAPI 3 document, generated from the handler annotations.
//! `deskclock-api openapi` prints it as YAML; CI checks docs/openapi.yaml matches.

use utoipa::{
    Modify, OpenApi,
    openapi::security::{ApiKey, ApiKeyValue, SecurityScheme},
};

use crate::{
    auth::CurrentUser,
    domain::{AuthorType, Channel, Priority, Role, sla::ClockState, status::Status},
    error::{ErrorBody, ErrorDetail},
    http,
    services::{canned, customers, reports, settings, tickets, users},
};

struct SessionCookie;

impl Modify for SessionCookie {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        let components = openapi.components.get_or_insert_with(Default::default);
        components.add_security_scheme(
            "session",
            SecurityScheme::ApiKey(ApiKey::Cookie(ApiKeyValue::with_description(
                crate::auth::SESSION_COOKIE,
                "Opaque session token set by POST /api/v1/auth/login. State-changing requests must also send \
                 the `X-Deskclock-CSRF: 1` header.",
            ))),
        );
    }
}

#[derive(OpenApi)]
#[openapi(
    info(
        title = "Deskclock API",
        description = "A small-team helpdesk where every ticket carries first-response and resolution SLA clocks \
                       measured in business hours.",
        license(name = "MIT", identifier = "MIT"),
    ),
    paths(
        http::public::health, http::public::workspace, http::public::submit,
        http::auth::login, http::auth::logout, http::auth::me, http::auth::session, http::auth::change_password,
        http::users::list, http::users::create, http::users::update,
        http::customers::list, http::customers::create, http::customers::get, http::customers::update,
        http::customers::delete,
        http::tickets::list, http::tickets::create, http::tickets::get, http::tickets::update,
        http::tickets::change_status, http::tickets::add_message,
        http::reports::dashboard, http::reports::sla,
        http::settings::get, http::settings::put, http::settings::get_hours, http::settings::put_hours,
        http::settings::list_holidays, http::settings::add_holiday, http::settings::delete_holiday,
        http::settings::list_policies, http::settings::put_policies,
        http::canned::list, http::canned::create, http::canned::update, http::canned::delete,
    ),
    components(schemas(
        ErrorBody, ErrorDetail, CurrentUser, Role, Priority, Channel, AuthorType, Status, ClockState,
        users::User, users::NewUser, users::UserPatch, users::LoginRequest, users::PasswordChange,
        customers::Customer, customers::CustomerInput,
        tickets::Ticket, tickets::TicketDetail, tickets::TicketPage, tickets::SlaClock, tickets::Message,
        tickets::TicketEvent, tickets::CustomerRef, tickets::UserRef, tickets::MinutesLeft, tickets::NewTicket,
        tickets::TicketPatch, tickets::StatusChange, tickets::NewMessage, tickets::NewMessageKind,
        tickets::SlaFilter, tickets::TicketSort,
        settings::WorkspaceSettings, settings::BusinessHours, settings::BusinessDay, settings::Holiday,
        settings::NewHoliday, settings::SlaPolicy,
        canned::CannedResponse, canned::CannedInput,
        reports::Dashboard, reports::StatusCounts, reports::Compliance, reports::SlaReport,
        reports::ReportSummary, reports::PriorityRow, reports::AgentRow, reports::DailyRow,
        http::auth::Session, http::public::Health, http::public::PublicWorkspace, http::public::PublicRequest, http::public::PublicReceipt,
    )),
    modifiers(&SessionCookie),
    tags(
        (name = "auth", description = "Sign in and sessions"),
        (name = "tickets", description = "Tickets, conversations and the lifecycle"),
        (name = "customers", description = "The people who raise tickets"),
        (name = "team", description = "Team members (agents and admins)"),
        (name = "reports", description = "Dashboard and SLA compliance"),
        (name = "settings", description = "Business hours, holidays and SLA policies"),
        (name = "canned responses", description = "Reusable reply snippets"),
        (name = "public", description = "The public request form"),
        (name = "meta", description = "Health"),
    )
)]
pub struct ApiDoc;

/// The document as YAML, exactly as committed in docs/openapi.yaml.
pub fn yaml() -> String {
    ApiDoc::openapi()
        .to_yaml()
        .expect("OpenAPI document serialises")
}
