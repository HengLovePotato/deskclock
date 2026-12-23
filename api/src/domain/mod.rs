//! Pure business rules with no I/O: the business calendar, SLA clock maths,
//! the ticket state machine and input validation. Everything here is unit tested.

pub mod calendar;
pub mod sla;
pub mod status;
pub mod validation;

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

macro_rules! text_enum {
    ($(#[$meta:meta])* $name:ident { $($variant:ident => $text:literal),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, sqlx::Type, ToSchema)]
        #[serde(rename_all = "snake_case")]
        #[sqlx(type_name = "text", rename_all = "snake_case")]
        pub enum $name { $($variant),+ }

        impl $name {
            pub const ALL: &'static [$name] = &[$($name::$variant),+];

            pub fn as_str(self) -> &'static str {
                match self { $($name::$variant => $text),+ }
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(self.as_str())
            }
        }
    };
}

text_enum! {
    /// What a team member may do. Admins manage the team, the calendar and SLA policies.
    Role { Admin => "admin", Agent => "agent" }
}

text_enum! {
    /// Ticket priority; each has its own SLA policy.
    Priority { Low => "low", Normal => "normal", High => "high", Urgent => "urgent" }
}

text_enum! {
    /// Where a ticket came from.
    Channel { Web => "web", Email => "email", Phone => "phone" }
}

text_enum! {
    /// Who wrote a ticket message.
    AuthorType { Agent => "agent", Customer => "customer" }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enums_serialise_as_lowercase_text() {
        assert_eq!(
            serde_json::to_string(&Priority::Urgent).unwrap(),
            "\"urgent\""
        );
        assert_eq!(
            serde_json::from_str::<Role>("\"agent\"").unwrap(),
            Role::Agent
        );
        assert_eq!(Channel::Phone.to_string(), "phone");
        assert_eq!(Priority::ALL.len(), 4);
    }
}
