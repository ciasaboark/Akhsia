//! What has been typed into the connection window, and the connection it makes.

use akhsia_ai::connection::{Connection, ConnectionKind, Deployment, Secret};
use akhsia_ai::limits::TokenLimits;
use akhsia_ai::model::ReasoningLevel;

use crate::application_database::assistant::StoredSecrets;

#[derive(Clone, Debug, Default)]
pub(super) struct ConnectionDraft {
    pub(super) name: String,
    pub(super) server: String,
    pub(super) api_key: String,
    pub(super) model: Option<String>,
    pub(super) reasoning: Option<ReasoningLevel>,
    pub(super) show_thinking: bool,
    pub(super) daily_limit: String,
    pub(super) monthly_limit: String,
    /// The deployments of an Azure OpenAI resource, as typed. Blank rows are kept until they are filled in or removed.
    pub(super) deployments: Vec<Deployment>,
}

/// Reads a token limit. Blank is unlimited; digits may be grouped with commas, spaces or underscores.
pub(super) fn parse_limit(text: &str) -> Result<Option<u64>, String> {
    let digits: String = text.chars().filter(|c| !matches!(c, ',' | ' ' | '_')).collect();
    if digits.is_empty() {
        return Ok(None);
    }
    match digits.parse::<u64>() {
        Ok(limit) if limit > 0 => Ok(Some(limit)),
        _ => Err(format!("\"{}\" is not a number of tokens. Leave the limit empty for none.", text.trim())),
    }
}

impl ConnectionDraft {
    pub(super) fn of(connection: &Connection, secrets: &StoredSecrets) -> Self {
        let limit = |limit: Option<u64>| limit.map(|limit| limit.to_string()).unwrap_or_default();
        Self {
            name: connection.name.clone(),
            server: connection.base_url.clone().unwrap_or_default(),
            // A token that is kept is never shown: the field starts empty, and typing a value replaces it.
            api_key: if connection.kind.needs_api_key() { secrets.api_key.expose().to_owned() } else { String::new() },
            model: connection.defaults.model.clone(),
            reasoning: connection.defaults.reasoning,
            show_thinking: connection.defaults.show_thinking,
            daily_limit: limit(connection.limits.daily),
            monthly_limit: limit(connection.limits.monthly),
            deployments: connection.deployments.clone(),
        }
    }

    /// The connection and secrets as typed, on top of `base`.
    pub(super) fn build(&self, base: &Connection, secrets: &StoredSecrets) -> Result<(Connection, StoredSecrets), String> {
        let mut connection = base.clone();
        let mut secrets = secrets.clone();
        if connection.kind.allows_several() {
            connection.name = self.name.trim().to_owned();
            connection.base_url = Some(self.server.trim().trim_end_matches('/').to_owned());
        }
        if connection.kind.needs_api_key() {
            let key = self.api_key.trim();
            if key.is_empty() {
                return Err("Enter an API key.".to_owned());
            }
            secrets.api_key = Secret::new(key);
        } else if connection.kind.takes_optional_token() {
            // Blank keeps the token already saved, so that it need not be typed again to change the server.
            let token = self.api_key.trim();
            if !token.is_empty() {
                secrets.api_key = Secret::new(token);
            }
        }
        if connection.kind == ConnectionKind::AzureOpenAi {
            connection.deployments = self.deployments.clone();
        }
        connection.defaults.model = self.model.clone();
        connection.defaults.reasoning = self.reasoning;
        connection.defaults.show_thinking = self.show_thinking;
        connection.limits = TokenLimits { daily: parse_limit(&self.daily_limit)?, monthly: parse_limit(&self.monthly_limit)? };
        Ok((connection, secrets))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limits_accept_grouped_digits_and_blank() {
        assert_eq!(parse_limit(" "), Ok(None));
        assert_eq!(parse_limit("1,000 000"), Ok(Some(1_000_000)));
        assert!(parse_limit("0").is_err());
        assert!(parse_limit("ten").is_err());
    }

    #[test]
    fn a_saved_token_is_never_shown_and_blank_keeps_it() {
        let base = Connection { base_url: Some("http://10.0.0.5:8000/v1".into()), ..Connection::new("a", ConnectionKind::OpenAiCompatible, "Lab") };
        let saved = StoredSecrets { api_key: Secret::new("saved-token"), ..StoredSecrets::default() };
        let mut draft = ConnectionDraft::of(&base, &saved);
        assert!(draft.api_key.is_empty(), "the field starts empty, not with the token");
        let (_, kept) = draft.build(&base, &saved).unwrap();
        assert_eq!(kept.api_key.expose(), "saved-token", "blank keeps the token");
        draft.api_key = " new-token ".into();
        let (_, replaced) = draft.build(&base, &saved).unwrap();
        assert_eq!(replaced.api_key.expose(), "new-token");
        // A server without a token needs none.
        let (_, none) = ConnectionDraft::of(&base, &StoredSecrets::default()).build(&base, &StoredSecrets::default()).unwrap();
        assert!(none.api_key.is_empty());
    }

    #[test]
    fn an_azure_connection_keeps_its_deployments_and_its_key() {
        let base = Connection { base_url: Some("https://acme.openai.azure.com".into()), ..Connection::new("a", ConnectionKind::AzureOpenAi, "") };
        let mut draft = ConnectionDraft::of(&base, &StoredSecrets::default());
        draft.name = " Prod ".into();
        draft.server = "https://acme.openai.azure.com/".into();
        draft.deployments = vec![Deployment { name: "prod-mini".into(), model: "gpt-5-mini".into() }];
        assert!(draft.build(&base, &StoredSecrets::default()).is_err(), "a key is needed");
        draft.api_key = " key ".into();
        let (connection, secrets) = draft.build(&base, &StoredSecrets::default()).unwrap();
        assert_eq!(connection.name, "Prod");
        assert_eq!(connection.base_url.as_deref(), Some("https://acme.openai.azure.com"));
        assert_eq!(connection.deployments, draft.deployments);
        assert_eq!(secrets.api_key.expose(), "key");
    }

    #[test]
    fn a_key_connection_needs_a_key() {
        let base = Connection::new("a", ConnectionKind::Claude, "");
        let mut draft = ConnectionDraft::of(&base, &StoredSecrets::default());
        assert!(draft.build(&base, &StoredSecrets::default()).is_err());
        draft.api_key = " key ".into();
        draft.daily_limit = "5000".into();
        let (connection, secrets) = draft.build(&base, &StoredSecrets::default()).unwrap();
        assert_eq!(secrets.api_key.expose(), "key");
        assert_eq!(connection.limits.daily, Some(5000));
    }
}
