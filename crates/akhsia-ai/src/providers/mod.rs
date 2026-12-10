//! The adapters. Each translates the neutral conversation to and from one wire format.

pub mod azure_openai;
pub mod chat_completions;
pub mod claude;
pub mod ollama;
pub mod openai;

use crate::connection::{Connection, ConnectionKind, Secret};
use crate::provider::Provider;

/// The provider for a connection. `secret` is the API key, or for a sign-in the current access token.
pub fn for_connection(connection: &Connection, secret: Secret) -> Box<dyn Provider> {
    match connection.kind {
        ConnectionKind::Claude => Box::new(claude::Claude::new(connection.base_url.as_deref(), secret)),
        ConnectionKind::OpenAiApiKey => {
            Box::new(openai::OpenAi::new(connection.base_url.as_deref(), secret, openai::Auth::ApiKey))
        }
        ConnectionKind::OpenAiSignIn => {
            Box::new(openai::OpenAi::new(connection.base_url.as_deref(), secret, openai::Auth::SignIn))
        }
        ConnectionKind::Ollama => Box::new(ollama::Ollama::new(
            connection.base_url.as_deref().unwrap_or(crate::connection::DEFAULT_OLLAMA_URL),
            secret,
        )),
        ConnectionKind::OpenAiCompatible => Box::new(chat_completions::ChatCompletions::new(connection.base_url.as_deref().unwrap_or_default(), secret)),
        ConnectionKind::AzureOpenAi => Box::new(azure_openai::AzureOpenAi::new(
            connection.base_url.as_deref().unwrap_or_default(),
            connection.deployments.clone(),
            secret,
        )),
    }
}

/// An address without a trailing slash, or the default when none was given.
fn base(url: Option<&str>, default: &str) -> String {
    url.map(str::trim).filter(|url| !url.is_empty()).unwrap_or(default).trim_end_matches('/').to_owned()
}

#[cfg(test)]
pub(crate) mod fake_server;
