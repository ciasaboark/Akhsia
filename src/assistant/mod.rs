//! The application's side of the optional AI assistant: what the windows use, between the core crate (which talks to
//! the providers and runs a turn) and the rest of the app.

pub(crate) mod chat_images;
pub(crate) mod commands;
pub(crate) mod gates;
pub(crate) mod selection;
pub(crate) mod service;
pub(crate) mod session;
pub(crate) mod status;
pub(crate) mod times;
pub(crate) mod toolbox;
pub(crate) mod tools;
pub(crate) mod window_tools;
pub(crate) mod transcript;
