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
    OpenAiCompatible,
    AzureOpenAi,
}

impl ConnectionKind {
    /// The order in which providers are offered.
    pub const ALL: [Self; 6] = [Self::Claude, Self::OpenAiApiKey, Self::OpenAiSignIn, Self::Ollama, Self::OpenAiCompatible, Self::AzureOpenAi];

    pub fn id(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::OpenAiApiKey => "openai_api_key",
            Self::OpenAiSignIn => "openai_sign_in",
            Self::Ollama => "ollama",
            Self::OpenAiCompatible => "openai_compatible",
            Self::AzureOpenAi => "azure_openai",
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
            Self::OpenAiCompatible => "OpenAI Compatible",
            Self::AzureOpenAi => "Azure OpenAI",
        }
    }

    /// The name shown where a kind is chosen to be set up. Kinds still in testing say so there, and only there: a
    /// connection that exists is named by its kind and its name alone.
    pub fn offered_title(self) -> String {
        if self.beta() { format!("{} (beta)", self.title()) } else { self.title().to_owned() }
    }

    /// Whether the kind is still being tried out.
    pub fn beta(self) -> bool {
        matches!(self, Self::AzureOpenAi)
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Claude => "Anthropic's Claude models, paid for with an API key.",
            Self::OpenAiApiKey => "OpenAI's models, paid for with an API key.",
            Self::OpenAiSignIn => "OpenAI's models, using the allowance of your ChatGPT plan.",
            Self::Ollama => "Models served by Ollama, on this computer or another one you choose.",
            Self::OpenAiCompatible => "A server that speaks the OpenAI chat API, such as a model server on your network.",
            Self::AzureOpenAi => "OpenAI's models in your own Azure resource, paid for with an API key.",
        }
    }

    /// Whether more than one connection of the kind may exist, each with its own name.
    pub fn allows_several(self) -> bool {
        matches!(self, Self::Ollama | Self::OpenAiCompatible | Self::AzureOpenAi)
    }

    pub fn needs_api_key(self) -> bool {
        matches!(self, Self::Claude | Self::OpenAiApiKey | Self::AzureOpenAi)
    }

    /// Whether the server may be given an API token, which is optional: many local servers need none.
    pub fn takes_optional_token(self) -> bool {
        matches!(self, Self::Ollama | Self::OpenAiCompatible)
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

/// A model deployment in an Azure OpenAI resource. Azure does not say over a key which deployments exist, so the user
/// names each one and says which model it runs. The model decides what the deployment can do.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Deployment {
    /// The name given to the deployment in Azure. It is sent as the model of each request.
    pub name: String,
    /// The model the deployment runs, such as `gpt-5-mini`.
    pub model: String,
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
    /// The deployments of an Azure OpenAI resource. Other kinds have none.
    #[serde(default)]
    pub deployments: Vec<Deployment>,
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
            deployments: Vec::new(),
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
        if self.kind == ConnectionKind::AzureOpenAi {
            // The key is sent to this address, so it must be a secure one.
            if !url.starts_with("https://") {
                return Err("The resource address must start with https://.".to_owned());
            }
            return self.validate_deployments();
        }
        if !(url.starts_with("http://") || url.starts_with("https://")) {
            return Err("The server address must start with http:// or https://.".to_owned());
        }
        Ok(())
    }

    /// Checks the deployments of an Azure OpenAI resource: each needs a name and a model, and no two share a name.
    pub fn validate_deployments(&self) -> Result<(), String> {
        if self.deployments.is_empty() {
            return Err("Add at least one deployment.".to_owned());
        }
        let mut names: Vec<String> = Vec::new();
        for deployment in &self.deployments {
            let name = deployment.name.trim();
            if name.is_empty() {
                return Err("Every deployment needs its name from Azure.".to_owned());
            }
            if deployment.model.trim().is_empty() {
                return Err(format!("Say which model the deployment \"{name}\" runs."));
            }
            if names.contains(&name.to_lowercase()) {
                return Err(format!("More than one deployment is named \"{name}\"."));
            }
            names.push(name.to_lowercase());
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
    fn openai_compatible_servers_have_unique_names_and_addresses() {
        let first = Connection { base_url: Some("http://10.0.0.5:8000/v1".into()), ..Connection::new("1", ConnectionKind::OpenAiCompatible, "Lab") };
        assert_eq!(first.title(), "OpenAI Compatible (Lab)");
        assert!(first.validate(&[]).is_ok());
        // Another kind with the same name is a different connection.
        let home = Connection { base_url: Some("http://127.0.0.1:11434".into()), ..Connection::new("2", ConnectionKind::Ollama, "Lab") };
        assert!(home.validate(std::slice::from_ref(&first)).is_ok());
        let same = Connection { base_url: Some("https://other.example/v1".into()), ..Connection::new("3", ConnectionKind::OpenAiCompatible, " lab ") };
        assert!(same.validate(std::slice::from_ref(&first)).is_err());
        // No address, or one that is not web.
        assert!(Connection::new("4", ConnectionKind::OpenAiCompatible, "Other").validate(&[]).is_err());
        let ftp = Connection { base_url: Some("ftp://x".into()), ..Connection::new("5", ConnectionKind::OpenAiCompatible, "Other") };
        assert!(ftp.validate(&[]).is_err());
        assert!(ConnectionKind::OpenAiCompatible.takes_optional_token() && ConnectionKind::Ollama.takes_optional_token());
        assert!(!ConnectionKind::Claude.takes_optional_token());
        assert_eq!(ConnectionKind::from_id("openai_compatible"), Some(ConnectionKind::OpenAiCompatible));
    }

    /// The Azure kind is in testing: it is named as such where it is chosen, and not once it is set up.
    #[test]
    fn azure_is_beta_where_it_is_chosen_and_plain_once_set_up() {
        assert!(ConnectionKind::AzureOpenAi.beta());
        assert_eq!(ConnectionKind::AzureOpenAi.offered_title(), "Azure OpenAI (beta)");
        assert!(!ConnectionKind::OpenAiApiKey.beta());
        assert_eq!(ConnectionKind::OpenAiApiKey.offered_title(), "OpenAI (API Key)");
        let set_up = Connection { base_url: Some("https://acme.openai.azure.com".into()), deployments: vec![deployment("prod", "gpt-5")], ..Connection::new("1", ConnectionKind::AzureOpenAi, "Prod") };
        assert_eq!(set_up.title(), "Azure OpenAI (Prod)");
    }

    fn deployment(name: &str, model: &str) -> Deployment {
        Deployment { name: name.into(), model: model.into() }
    }

    /// Several resources may be set up, each under its own name, and each needs a key that is sent only over https.
    #[test]
    fn azure_resources_have_unique_names_and_secure_addresses() {
        let first = Connection { base_url: Some("https://acme.openai.azure.com".into()), deployments: vec![deployment("prod", "gpt-5")], ..Connection::new("1", ConnectionKind::AzureOpenAi, "Prod") };
        assert!(first.validate(&[]).is_ok());
        let second = Connection { base_url: Some("https://other.openai.azure.com".into()), deployments: vec![deployment("prod", "gpt-5")], ..Connection::new("2", ConnectionKind::AzureOpenAi, "Prod") };
        assert!(second.validate(std::slice::from_ref(&first)).is_err(), "the same name twice is refused");
        let renamed = Connection { name: "Test".into(), ..second.clone() };
        assert!(renamed.validate(std::slice::from_ref(&first)).is_ok(), "another name is fine");
        // A plain-HTTP address would send the key in the clear.
        let plain = Connection { base_url: Some("http://acme.openai.azure.com".into()), ..renamed.clone() };
        assert!(plain.validate(&[]).unwrap_err().contains("https://"));
        let missing = Connection { base_url: None, ..renamed };
        assert!(missing.validate(&[]).is_err());
    }

    #[test]
    fn azure_needs_deployments_with_a_name_and_a_model_each() {
        let base = Connection { base_url: Some("https://acme.openai.azure.com".into()), ..Connection::new("1", ConnectionKind::AzureOpenAi, "Prod") };
        assert!(base.validate(&[]).unwrap_err().contains("at least one deployment"));
        let blank_name = Connection { deployments: vec![deployment(" ", "gpt-5")], ..base.clone() };
        assert!(blank_name.validate(&[]).unwrap_err().contains("name"));
        let no_model = Connection { deployments: vec![deployment("prod", " ")], ..base.clone() };
        assert!(no_model.validate(&[]).unwrap_err().contains("model"));
        let twice = Connection { deployments: vec![deployment("prod", "gpt-5"), deployment("PROD", "gpt-4o")], ..base.clone() };
        assert!(twice.validate(&[]).unwrap_err().contains("More than one"));
        let fine = Connection { deployments: vec![deployment("prod", "gpt-5"), deployment("cheap", "gpt-5-mini")], ..base };
        assert!(fine.validate(&[]).is_ok());
    }

    #[test]
    fn a_secret_is_not_printed() {
        assert_eq!(format!("{:?}", Secret::new("sk-value")), "Secret(set)");
    }
}
