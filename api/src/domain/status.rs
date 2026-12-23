//! The ticket lifecycle as an explicit state machine.
//!
//! ```text
//! new ──► open ◄──► pending
//!  │       │  ▲        │
//!  │       ▼  │        │
//!  └────► resolved ◄───┘
//!           │
//!           ▼
//!         closed (terminal)
//! ```
//!
//! The resolution clock runs only in `new` and `open`; `pending` and
//! `resolved` pause it, `closed` ends it.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, sqlx::Type, ToSchema)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum Status {
    New,
    Open,
    Pending,
    Resolved,
    Closed,
}

impl Status {
    pub const ALL: [Status; 5] = [
        Status::New,
        Status::Open,
        Status::Pending,
        Status::Resolved,
        Status::Closed,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Status::New => "new",
            Status::Open => "open",
            Status::Pending => "pending",
            Status::Resolved => "resolved",
            Status::Closed => "closed",
        }
    }

    /// Whether the resolution clock runs in this status.
    pub fn clock_runs(self) -> bool {
        matches!(self, Status::New | Status::Open)
    }

    /// The pause reason recorded while in this status, if it pauses the clock.
    pub fn pause_reason(self) -> Option<&'static str> {
        match self {
            Status::Pending => Some("pending"),
            Status::Resolved => Some("resolved"),
            _ => None,
        }
    }

    pub fn is_done(self) -> bool {
        matches!(self, Status::Resolved | Status::Closed)
    }

    /// Statuses reachable from this one by an explicit status change.
    pub fn allowed_next(self) -> &'static [Status] {
        match self {
            Status::New => &[Status::Open, Status::Pending, Status::Resolved],
            Status::Open => &[Status::Pending, Status::Resolved],
            Status::Pending => &[Status::Open, Status::Resolved],
            Status::Resolved => &[Status::Open, Status::Closed],
            Status::Closed => &[],
        }
    }

    pub fn can_become(self, next: Status) -> bool {
        self.allowed_next().contains(&next)
    }
}

impl std::fmt::Display for Status {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum TransitionError {
    #[error("can't move a ticket from {from} to {to}")]
    NotAllowed { from: Status, to: Status },
    #[error("the ticket is closed; open a new ticket instead")]
    Closed,
}

/// What kind of message was added to a ticket.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessageKind {
    /// A public reply from an agent to the customer.
    Reply,
    /// An internal note, visible to the team only.
    Note,
    /// A message from the customer (via the request form or logged by an agent).
    Customer,
}

/// Decides the ticket's status after a message, applying the automatic rules:
///
/// * a public agent reply on a `new` ticket opens it, unless the agent picks another status;
/// * a customer message on a `pending` or `resolved` ticket reopens it;
/// * nothing can be added to a `closed` ticket.
///
/// `requested` is the status the agent chose with the reply ("reply and set pending").
/// Returns the new status, or `None` if it stays the same.
pub fn status_after_message(
    current: Status,
    kind: MessageKind,
    requested: Option<Status>,
) -> Result<Option<Status>, TransitionError> {
    if current == Status::Closed {
        return Err(TransitionError::Closed);
    }
    let next = match kind {
        MessageKind::Customer => match current {
            Status::Pending | Status::Resolved => Some(Status::Open),
            _ => None,
        },
        MessageKind::Reply => match requested {
            Some(s) if s == current => None,
            Some(s) => Some(s),
            None if current == Status::New => Some(Status::Open),
            None => None,
        },
        MessageKind::Note => match requested {
            Some(s) if s == current => None,
            other => other,
        },
    };
    match next {
        Some(to) if !current.can_become(to) => {
            Err(TransitionError::NotAllowed { from: current, to })
        }
        other => Ok(other),
    }
}

/// Validates an explicit status change.
pub fn check_transition(from: Status, to: Status) -> Result<(), TransitionError> {
    if from == Status::Closed {
        return Err(TransitionError::Closed);
    }
    if from.can_become(to) {
        Ok(())
    } else {
        Err(TransitionError::NotAllowed { from, to })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Status::*;

    #[test]
    fn transition_table() {
        let allowed = [
            (New, Open),
            (New, Pending),
            (New, Resolved),
            (Open, Pending),
            (Open, Resolved),
            (Pending, Open),
            (Pending, Resolved),
            (Resolved, Open),
            (Resolved, Closed),
        ];
        for from in Status::ALL {
            for to in Status::ALL {
                assert_eq!(
                    from.can_become(to),
                    allowed.contains(&(from, to)),
                    "{from} -> {to}"
                );
            }
        }
    }

    #[test]
    fn closed_is_terminal() {
        assert_eq!(check_transition(Closed, Open), Err(TransitionError::Closed));
        assert!(Closed.allowed_next().is_empty());
    }

    #[test]
    fn cannot_skip_resolved_to_close() {
        assert_eq!(
            check_transition(Open, Closed),
            Err(TransitionError::NotAllowed {
                from: Open,
                to: Closed
            })
        );
    }

    #[test]
    fn clock_runs_only_while_new_or_open() {
        assert!(New.clock_runs() && Open.clock_runs());
        assert!(!Pending.clock_runs() && !Resolved.clock_runs() && !Closed.clock_runs());
        assert_eq!(Pending.pause_reason(), Some("pending"));
        assert_eq!(Resolved.pause_reason(), Some("resolved"));
        assert_eq!(Open.pause_reason(), None);
    }

    #[test]
    fn first_reply_opens_a_new_ticket() {
        assert_eq!(
            status_after_message(New, MessageKind::Reply, None),
            Ok(Some(Open))
        );
    }

    #[test]
    fn reply_can_set_pending_or_resolved() {
        assert_eq!(
            status_after_message(New, MessageKind::Reply, Some(Pending)),
            Ok(Some(Pending))
        );
        assert_eq!(
            status_after_message(Open, MessageKind::Reply, Some(Resolved)),
            Ok(Some(Resolved))
        );
        assert_eq!(
            status_after_message(Open, MessageKind::Reply, Some(Open)),
            Ok(None)
        );
    }

    #[test]
    fn reply_on_open_keeps_status() {
        assert_eq!(
            status_after_message(Open, MessageKind::Reply, None),
            Ok(None)
        );
        assert_eq!(
            status_after_message(Pending, MessageKind::Reply, None),
            Ok(None)
        );
    }

    #[test]
    fn reply_with_invalid_status_is_rejected() {
        assert_eq!(
            status_after_message(Open, MessageKind::Reply, Some(Closed)),
            Err(TransitionError::NotAllowed {
                from: Open,
                to: Closed
            })
        );
    }

    #[test]
    fn customer_message_reopens_waiting_or_resolved_tickets() {
        assert_eq!(
            status_after_message(Pending, MessageKind::Customer, None),
            Ok(Some(Open))
        );
        assert_eq!(
            status_after_message(Resolved, MessageKind::Customer, None),
            Ok(Some(Open))
        );
        assert_eq!(
            status_after_message(New, MessageKind::Customer, None),
            Ok(None)
        );
        assert_eq!(
            status_after_message(Open, MessageKind::Customer, None),
            Ok(None)
        );
    }

    #[test]
    fn customer_message_ignores_requested_status() {
        assert_eq!(
            status_after_message(Open, MessageKind::Customer, Some(Resolved)),
            Ok(None)
        );
    }

    #[test]
    fn notes_keep_status_unless_asked() {
        assert_eq!(status_after_message(New, MessageKind::Note, None), Ok(None));
        assert_eq!(
            status_after_message(Open, MessageKind::Note, Some(Pending)),
            Ok(Some(Pending))
        );
        assert_eq!(
            status_after_message(New, MessageKind::Note, Some(Open)),
            Ok(Some(Open))
        );
        assert_eq!(
            status_after_message(Pending, MessageKind::Note, Some(Closed)),
            Err(TransitionError::NotAllowed {
                from: Pending,
                to: Closed
            })
        );
    }

    #[test]
    fn nothing_can_be_added_to_closed_tickets() {
        for kind in [MessageKind::Reply, MessageKind::Note, MessageKind::Customer] {
            assert_eq!(
                status_after_message(Closed, kind, None),
                Err(TransitionError::Closed)
            );
        }
    }
}
