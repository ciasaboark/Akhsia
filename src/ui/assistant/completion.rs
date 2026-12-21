//! The choices that complete what is being typed in the composer: a command after `/`, or an open report after `@`.
//!
//! The choices are listed at the cursor, and the highlighted one is taken with Tab or Enter. Commands and reports are
//! completed by the same rules.
//!
//! The same list is also a picker: `/model` and the like list what can be chosen, with the current one checked, and
//! taking a choice applies it instead of writing anything.

use akhsia_ai::model::ReasoningLevel;

use crate::assistant::commands::COMMANDS;

/// What taking a choice of a picker changes, for this chat.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Pick {
    /// The connection, by id.
    Connection(String),
    Model(String),
    /// The reasoning level; `None` is the model's default.
    Reasoning(Option<ReasoningLevel>),
    /// Whether the model's thinking is shown.
    Thinking(bool),
}

/// One thing the composer can be completed to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Choice {
    /// What the composer gets in place of the text typed, such as `/new` or `@Sales`.
    pub(crate) insert: String,
    /// What the list shows first, such as `/new` or the report's title.
    pub(crate) label: String,
    /// A few words on what it does, shown after the label. Empty when there is nothing to say.
    pub(crate) summary: String,
    /// What it changes, for a choice of a picker; such a choice writes nothing.
    pub(crate) pick: Option<Pick>,
    /// For a choice of a picker, whether it is the current one, which is checked.
    pub(crate) checked: Option<bool>,
}

impl Choice {
    /// A choice of a picker.
    pub(crate) fn picked(label: impl Into<String>, summary: impl Into<String>, pick: Pick, checked: bool) -> Self {
        Self { insert: String::new(), label: label.into(), summary: summary.into(), pick: Some(pick), checked: Some(checked) }
    }
}

/// The choices for what is typed before the cursor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Completions {
    /// How many characters, counted back from the cursor, the choice replaces: the `/` or `@` and what follows it.
    pub(crate) replaces: usize,
    /// The choices in the order they are listed. Never empty.
    pub(crate) choices: Vec<Choice>,
    /// Whether this is a picker, opened by a command, rather than the completion of what is typed. A picker stays
    /// listed while nothing is typed, and starts on the current choice.
    pub(crate) picker: bool,
}

/// A picker of `choices`, or `None` when there is nothing to choose from.
pub(crate) fn picker(choices: Vec<Choice>) -> Option<Completions> {
    (!choices.is_empty()).then_some(Completions { replaces: 0, choices, picker: true })
}

/// The picker of connections: `(id, title)` in the order they are listed.
pub(crate) fn connection_picker(connections: &[(String, String)], current: Option<&str>) -> Option<Completions> {
    picker(
        connections
            .iter()
            .map(|(id, title)| Choice::picked(title, "", Pick::Connection(id.clone()), current == Some(id.as_str())))
            .collect(),
    )
}

/// The picker of a connection's models.
pub(crate) fn model_picker(models: &[String], current: Option<&str>) -> Option<Completions> {
    picker(models.iter().map(|model| Choice::picked(model, "", Pick::Model(model.clone()), current == Some(model.as_str()))).collect())
}

/// The picker of the reasoning levels a model has, after its default. `None` when it has none to choose from.
pub(crate) fn reasoning_picker(default: &str, levels: &[ReasoningLevel], current: Option<ReasoningLevel>) -> Option<Completions> {
    if levels.is_empty() {
        return None;
    }
    let default = Choice::picked(default, "The model's own level", Pick::Reasoning(None), current.is_none_or(|level| !levels.contains(&level)));
    let levels = levels.iter().map(|level| Choice::picked(level.label(), "", Pick::Reasoning(Some(*level)), current == Some(*level)));
    picker(std::iter::once(default).chain(levels).collect())
}

/// The picker that shows or hides the model's thinking.
pub(crate) fn thinking_picker(shown: bool) -> Option<Completions> {
    picker(vec![
        Choice::picked("On", "Show the model's thinking in its replies", Pick::Thinking(true), shown),
        Choice::picked("Off", "Show only the replies", Pick::Thinking(false), !shown),
    ])
}

/// The choices that complete what is typed before the cursor, or `None` when there are none. A command is completed
/// while its name is typed. A report is completed after an `@` that starts the message or follows a space, and the
/// reports come in the order they are to be listed, so the ones viewed most recently come first.
pub(crate) fn complete(before: &str, reports: &[(u64, String)]) -> Option<Completions> {
    if let Some(typed) = before.strip_prefix('/') {
        // Nothing after a space can be part of a command's name.
        if typed.contains(char::is_whitespace) {
            return None;
        }
        let choices: Vec<Choice> = COMMANDS
            .iter()
            .filter(|command| starts_with_ignoring_case(command.name, before) && !command.name.eq_ignore_ascii_case(before))
            .map(|command| Choice {
                insert: command.name.to_owned(),
                label: command.name.to_owned(),
                summary: command.summary.to_owned(),
                pick: None,
                checked: None,
            })
            .collect();
        return non_empty(before.chars().count(), choices);
    }
    // A report is completed after an `@` that starts the message or follows a space.
    let at = before.rfind('@')?;
    let preceded_by_space = before[..at].chars().last().map_or(true, char::is_whitespace);
    if !preceded_by_space {
        return None;
    }
    let typed = &before[at + 1..];
    let usable = |title: &str| !title.trim().is_empty() && !title.eq_ignore_ascii_case(typed);
    // Titles that start with what is typed come first, then those that have it inside.
    let starting = reports.iter().filter(|(_, title)| usable(title) && starts_with_ignoring_case(title, typed));
    let containing = reports.iter().filter(|(_, title)| usable(title) && !starts_with_ignoring_case(title, typed) && contains_ignoring_case(title, typed));
    let choices: Vec<Choice> = starting
        .chain(containing)
        .map(|(_, title)| Choice { insert: format!("@{title}"), label: title.clone(), summary: String::new(), pick: None, checked: None })
        .collect();
    non_empty(typed.chars().count() + 1, choices)
}

fn non_empty(replaces: usize, choices: Vec<Choice>) -> Option<Completions> {
    (!choices.is_empty()).then_some(Completions { replaces, choices, picker: false })
}

fn starts_with_ignoring_case(whole: &str, start: &str) -> bool {
    whole.to_lowercase().starts_with(&start.to_lowercase())
}

fn contains_ignoring_case(whole: &str, part: &str) -> bool {
    whole.to_lowercase().contains(&part.to_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reports() -> Vec<(u64, String)> {
        vec![(1, "Sales".into()), (2, "Stock levels".into())]
    }

    fn labels(completions: Option<Completions>) -> Vec<String> {
        completions.map(|completions| completions.choices.into_iter().map(|choice| choice.label).collect()).unwrap_or_default()
    }

    #[test]
    fn a_slash_lists_every_command_with_what_it_does() {
        let completions = complete("/", &reports()).unwrap();
        assert_eq!(completions.replaces, 1);
        assert_eq!(completions.choices.len(), COMMANDS.len());
        assert_eq!(completions.choices[0].label, "/new");
        assert_eq!(completions.choices[0].summary, "Start a new chat");
    }

    #[test]
    fn a_partly_typed_command_lists_the_commands_it_starts() {
        assert_eq!(labels(complete("/co", &reports())), ["/connection", "/compact", "/continue", "/copy"]);
        assert_eq!(labels(complete("/CO", &reports())), ["/connection", "/compact", "/continue", "/copy"], "case is not significant");
        assert_eq!(complete("/co", &reports()).unwrap().replaces, 3, "the whole typed name is replaced");
    }

    #[test]
    fn a_finished_command_or_one_that_matches_nothing_has_no_choices() {
        assert_eq!(complete("/new", &reports()), None, "already the whole name");
        assert_eq!(complete("/zzz", &reports()), None);
        assert_eq!(complete("/new ", &reports()), None, "the name is over once a space is typed");
    }

    #[test]
    fn a_report_is_completed_after_an_at_sign_that_starts_a_word() {
        let all = complete("@", &reports()).unwrap();
        assert_eq!(all.replaces, 1);
        assert_eq!(labels(Some(all)), ["Sales", "Stock levels"]);
        assert_eq!(labels(complete("@Sa", &reports())), ["Sales"]);
        let inside = complete("add a total to @st", &reports()).unwrap();
        assert_eq!(inside.replaces, 3);
        assert_eq!(inside.choices[0].insert, "@Stock levels");
    }

    #[test]
    fn reports_that_start_with_the_typed_text_come_before_those_that_contain_it() {
        let reports = vec![(1, "Old sales".to_owned()), (2, "Sales".to_owned()), (3, "Salesforce".to_owned())];
        assert_eq!(labels(complete("@sal", &reports)), ["Sales", "Salesforce", "Old sales"]);
        assert_eq!(labels(complete("@ales", &reports)), ["Old sales", "Sales", "Salesforce"], "a title with the text inside is found, in the order given");
    }

    #[test]
    fn the_reports_keep_the_order_they_are_given_in() {
        let reports = vec![(2, "Stock levels".to_owned()), (1, "Sales".to_owned())];
        assert_eq!(labels(complete("@", &reports)), ["Stock levels", "Sales"]);
    }

    #[test]
    fn an_at_sign_inside_a_word_is_not_a_reference() {
        assert_eq!(complete("mail@Sa", &reports()), None);
    }

    #[test]
    fn nothing_is_completed_for_a_report_that_is_not_open() {
        assert_eq!(complete("@Zed", &reports()), None);
        assert_eq!(complete("@Sales", &reports()), None, "the title is already typed");
    }

    fn checked(completions: &Completions) -> Vec<bool> {
        completions.choices.iter().map(|choice| choice.checked == Some(true)).collect()
    }

    #[test]
    fn completing_what_is_typed_is_not_a_picker() {
        let completions = complete("/mo", &reports()).unwrap();
        assert!(!completions.picker);
        assert!(completions.choices.iter().all(|choice| choice.pick.is_none() && choice.checked.is_none()));
    }

    #[test]
    fn a_picker_checks_the_current_choice_and_writes_nothing() {
        let models = vec!["small".to_owned(), "large".to_owned()];
        let picker = model_picker(&models, Some("large")).unwrap();
        assert!(picker.picker);
        assert_eq!(picker.replaces, 0, "nothing typed is replaced");
        assert_eq!(labels(Some(picker.clone())), ["small", "large"]);
        assert_eq!(checked(&picker), [false, true]);
        assert!(picker.choices.iter().all(|choice| choice.insert.is_empty()));
        assert_eq!(picker.choices[0].pick, Some(Pick::Model("small".into())));
        assert_eq!(checked(&model_picker(&models, Some("gone")).unwrap()), [false, false], "a model not listed checks none");
        assert_eq!(model_picker(&[], None), None, "nothing to choose from");
    }

    #[test]
    fn the_connection_picker_lists_titles_and_picks_ids() {
        let connections = vec![("a1".to_owned(), "Work".to_owned()), ("b2".to_owned(), "Home".to_owned())];
        let picker = connection_picker(&connections, Some("b2")).unwrap();
        assert_eq!(labels(Some(picker.clone())), ["Work", "Home"]);
        assert_eq!(checked(&picker), [false, true]);
        assert_eq!(picker.choices[1].pick, Some(Pick::Connection("b2".into())));
    }

    #[test]
    fn the_reasoning_picker_starts_with_the_default() {
        let levels = [ReasoningLevel::Low, ReasoningLevel::High];
        let picker = reasoning_picker("Default", &levels, Some(ReasoningLevel::High)).unwrap();
        assert_eq!(labels(Some(picker.clone())), ["Default", ReasoningLevel::Low.label(), ReasoningLevel::High.label()]);
        assert_eq!(checked(&picker), [false, false, true]);
        assert_eq!(picker.choices[0].pick, Some(Pick::Reasoning(None)));
        assert_eq!(checked(&reasoning_picker("Default", &levels, None).unwrap()), [true, false, false]);
        assert_eq!(
            checked(&reasoning_picker("Default", &levels, Some(ReasoningLevel::Medium)).unwrap()),
            [true, false, false],
            "a level the model does not have falls back to its default"
        );
        assert_eq!(reasoning_picker("Default", &[], None), None, "a model without levels has nothing to pick");
    }

    #[test]
    fn the_thinking_picker_is_on_and_off() {
        let shown = thinking_picker(true).unwrap();
        assert_eq!(labels(Some(shown.clone())), ["On", "Off"]);
        assert_eq!(checked(&shown), [true, false]);
        assert_eq!(checked(&thinking_picker(false).unwrap()), [false, true]);
        assert_eq!(shown.choices[1].pick, Some(Pick::Thinking(false)));
    }

    #[test]
    fn plain_text_has_no_completion() {
        assert_eq!(complete("hello there", &reports()), None);
        assert_eq!(complete("", &reports()), None);
    }
}
