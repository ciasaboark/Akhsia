//! The core of the optional AI assistant: what a conversation is made of, how providers are spoken to, which tools
//! exist and what each of them may do, and the loop that runs one turn.
//!
//! This crate has no user interface, no database and no knowledge of reports. The application supplies those through
//! [`agent::Host`], which makes everything here testable with a scripted provider and a fake host.

pub mod agent;
pub mod compaction;
pub mod connection;
pub mod error;
mod http;
pub mod limits;
pub mod model;
pub mod provider;
pub mod providers;
pub mod redact;
pub mod scripted;
pub mod signin;
pub mod steering;
pub mod tools;
