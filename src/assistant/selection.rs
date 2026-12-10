//! Which provider, model and reasoning level a conversation uses.

use akhsia_ai::model::ReasoningLevel;
use akhsia_ai::provider::ModelInfo;

use crate::application_database::assistant::{AssistantPreferences, StoredConnection};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Selection {
    pub(crate) connection: Option<String>,
    /// `None` is the first model the connection offers.
    pub(crate) model: Option<String>,
    pub(crate) reasoning: Option<ReasoningLevel>,
    pub(crate) show_thinking: bool,
}

impl Selection {
    /// A connection with what it starts with.
    pub(crate) fn of(stored: &StoredConnection) -> Self {
        let defaults = &stored.connection.defaults;
        Self {
            connection: Some(stored.connection.id.clone()),
            model: defaults.model.clone(),
            reasoning: defaults.reasoning,
            show_thinking: defaults.show_thinking,
        }
    }

    /// What is chosen when Akhsia starts: the preferred provider, otherwise the last one used, otherwise the first.
    pub(crate) fn initial(preferences: &AssistantPreferences, connections: &[StoredConnection]) -> Self {
        let find = |id: &Option<String>| connections.iter().find(|stored| Some(&stored.connection.id) == id.as_ref());
        let chosen = find(&preferences.preferred_connection)
            .map(|stored| (stored, preferences.preferred_model.clone()))
            .or_else(|| find(&preferences.last_connection).map(|stored| (stored, preferences.last_model.clone())))
            .or_else(|| connections.first().map(|stored| (stored, None)));
        match chosen {
            Some((stored, model)) => {
                let mut selection = Self::of(stored);
                selection.model = model.or(selection.model);
                selection.fit(connections);
                selection
            }
            None => Self::default(),
        }
    }

    /// Keeps the selection true to the connections that exist now.
    pub(crate) fn fit(&mut self, connections: &[StoredConnection]) {
        let Some(stored) = connections.iter().find(|stored| Some(&stored.connection.id) == self.connection.as_ref()) else {
            *self = connections.first().map(Self::of).unwrap_or_default();
            return;
        };
        if let Some(model) = self.model_info(stored)
            && !model.reasoning_levels.is_empty()
            && self.reasoning.is_some_and(|level| !model.reasoning_levels.contains(&level))
        {
            self.reasoning = None;
        }
    }

    /// The model a request would use, if the connection's models are known.
    pub(crate) fn model_id(&self, stored: &StoredConnection) -> Option<String> {
        self.model
            .clone()
            .or_else(|| stored.connection.defaults.model.clone())
            .or_else(|| stored.models.first().map(|model| model.id.clone()))
    }

    pub(crate) fn model_info<'a>(&self, stored: &'a StoredConnection) -> Option<&'a ModelInfo> {
        let id = self.model_id(stored)?;
        stored.models.iter().find(|model| model.id == id)
    }
}

#[cfg(test)]
mod tests {
    use akhsia_ai::connection::{Connection, ConnectionKind};

    use super::*;

    fn stored(id: &str, models: &[&str]) -> StoredConnection {
        StoredConnection {
            connection: Connection::new(id, ConnectionKind::Ollama, id),
            models: models.iter().map(|id| ModelInfo::named(*id)).collect(),
        }
    }

    #[test]
    fn the_preferred_provider_wins_then_the_last_used() {
        let connections = [stored("a", &["one"]), stored("b", &["two", "three"]), stored("c", &[])];
        let mut preferences = AssistantPreferences::default();
        assert_eq!(Selection::initial(&preferences, &connections).connection.as_deref(), Some("a"));
        preferences.last_connection = Some("c".into());
        assert_eq!(Selection::initial(&preferences, &connections).connection.as_deref(), Some("c"));
        preferences.preferred_connection = Some("b".into());
        preferences.preferred_model = Some("three".into());
        let selection = Selection::initial(&preferences, &connections);
        assert_eq!((selection.connection.as_deref(), selection.model.as_deref()), (Some("b"), Some("three")));
        assert_eq!(Selection::initial(&preferences, &[]), Selection::default());
    }

    #[test]
    fn a_removed_connection_gives_way_to_another() {
        let mut selection = Selection::of(&stored("gone", &[]));
        selection.fit(&[stored("a", &["one"])]);
        assert_eq!(selection.connection.as_deref(), Some("a"));
        assert_eq!(selection.model_id(&stored("a", &["one"])).as_deref(), Some("one"));
    }
}
