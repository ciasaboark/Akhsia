//! The application's side of the optional AI assistant: what the windows use, between the core crate (which talks to
//! the providers and runs a turn) and the rest of the app.

pub(crate) mod service;
pub(crate) mod status;
