//! The service layer: use cases that combine the domain rules with the database.
//! HTTP handlers stay thin and call into these.

pub mod canned;
pub mod customers;
pub mod reports;
pub mod settings;
pub mod tickets;
pub mod users;
