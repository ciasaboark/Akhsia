//! The connections a user has set up: which kinds exist, how many of each, and what they are called.

use serde::{Deserialize, Serialize};
use std::fmt;

use crate::limits::TokenLimits;
use crate::model::ReasoningLevel;

/// Where Ollama listens unless told otherwise.
pub const DEFAULT_OLLAMA_URL: &str = "http://127.0.0.1:11434";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConnectionKind {
    Claude,
    OpenAiApiKey,
    OpenAiSignIn,
    Ollama,
}

impl ConnectionKind {
    /// The order in which providers are offered.
    pub const ALL: [Self; 4] = [Self::Claude, Self::OpenAiApiKey, Self::OpenAiSignIn, Self::Ollama];

    pub fn id(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::OpenAiApiKey => "openai_api_key",
            Self::OpenAiSignIn => "openai_sign_in",
            Self::Ollama => "ollama",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.id() == id)
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Claude => "Claude",
            Self::OpenAiApiKey => "OpenAI (API Key)",
            Self::OpenAiSignIn => "OpenAI (signin)",
            Self::Ollama => "Ollama",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Claude => "Anthropic's Claude models, paid for with an API key.",
            Self::OpenAiApiKey => "OpenAI's models, paid for with an API key.",
            Self::OpenAiSignIn => "OpenAI's models, using the allowance of your ChatGPT plan.",
            Self::Ollama => "Models served by Ollama, on this computer or another one you choose.",
        }
    }

    /// Whether more than one connection of the kind may exist, each with its own name.
    pub fn allows_several(self) -> bool {
        self == Self::Ollama
    }

    pub fn needs_api_key(self) -> bool {
        matches!(self, Self::Claude | Self::OpenAiApiKey)
    }
}

/// A key or token. Its value stays out of debugging output.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Secret(String);

impl Secret {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    /// The value, for the request that needs it.
    pub fn expose(&self) -> &str {
        &self.0
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(if self.0.is_empty() { "Secret(empty)" } else { "Secret(set)" })
    }
}

/// What a new conversation starts with on a connection.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ConnectionDefaults {
    pub model: Option<String>,
    pub reasoning: Option<ReasoningLevel>,
    pub show_thinking: bool,
}

/// One configured connection. Its secrets are kept apart.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Connection {
    pub id: String,
    pub kind: ConnectionKind,
    /// The user's name for it. Only kinds that allow several have one.
    pub name: String,
    /// The server, for kinds whose server the user chooses.
    pub base_url: Option<String>,
    /// The account the connection is signed in to, when it has one.
    pub account: Option<String>,
    pub defaults: ConnectionDefaults,
    pub limits: TokenLimits,
}

impl Connection {
    pub fn new(id: impl Into<String>, kind: ConnectionKind, name: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            kind,
            name: name.into(),
            base_url: (kind == ConnectionKind::Ollama).then(|| DEFAULT_OLLAMA_URL.to_owned()),
            account: None,
            defaults: ConnectionDefaults::default(),
            limits: TokenLimits::default(),
        }
    }

    pub fn title(&self) -> String {
        if self.kind.allows_several() {
            format!("{} ({})", self.kind.title(), self.name)
        } else {
            self.kind.title().to_owned()
        }
    }

    /// Checks the connection against the others that exist.
    pub fn validate(&self, others: &[Connection]) -> Result<(), String> {
        let others = || others.iter().filter(|other| other.id != self.id && other.kind == self.kind);
        if !self.kind.allows_several() {
            if others().next().is_some() {
                return Err(format!("{} is already set up.", self.kind.title()));
            }
            return Ok(());
        }
        let name = self.name.trim();
        if name.is_empty() {
            return Err("Give the connection a name.".to_owned());
        }
        if others().any(|other| other.name.trim().to_lowercase() == name.to_lowercase()) {
            return Err(format!("Another {} connection is already named \"{name}\".", self.kind.title()));
        }
        let url = self.base_url.as_deref().unwrap_or_default().trim();
        if !(url.starts_with("http://") || url.starts_with("https://")) {
            return Err("The server address must start with http:// or https://.".to_owned());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_ollama_may_exist_twice_and_its_names_are_unique() {
        let claude = Connection::new("1", ConnectionKind::Claude, "");
        let again = Connection::new("2", ConnectionKind::Claude, "");
        assert!(again.validate(std::slice::from_ref(&claude)).is_err());
        assert!(claude.validate(std::slice::from_ref(&claude)).is_ok());

        let home = Connection::new("3", ConnectionKind::Ollama, "Home");
        assert!(Connection::new("4", ConnectionKind::Ollama, " home ").validate(std::slice::from_ref(&home)).is_err());
        assert!(Connection::new("5", ConnectionKind::Ollama, "Work").validate(std::slice::from_ref(&home)).is_ok());
        assert!(Connection::new("6", ConnectionKind::Ollama, "  ").validate(&[]).is_err());
        assert_eq!(home.title(), "Ollama (Home)");
    }

    #[test]
    fn a_secret_is_not_printed() {
        assert_eq!(format!("{:?}", Secret::new("sk-value")), "Secret(set)");
    }
}
