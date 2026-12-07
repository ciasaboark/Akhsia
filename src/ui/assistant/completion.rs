//! The choices that complete what is being typed in the composer: a command after `/`, or an open report after `@`.
//!
//! The choices are listed at the cursor, and the highlighted one is taken with Tab or Enter. Commands and reports are
//! completed by the same rules.

use crate::assistant::commands::COMMANDS;

/// One thing the composer can be completed to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Choice {
    /// What the composer gets in place of the text typed, such as `/new` or `@Sales`.
    pub(crate) insert: String,
    /// What the list shows first, such as `/new` or the report's title.
    pub(crate) label: String,
    /// A few words on what it does, shown after the label. Empty when there is nothing to say.
    pub(crate) summary: String,
}

/// The choices for what is typed before the cursor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Completions {
    /// How many characters, counted back from the cursor, the choice replaces: the `/` or `@` and what follows it.
    pub(crate) replaces: usize,
    /// The choices in the order they are listed. Never empty.
    pub(crate) choices: Vec<Choice>,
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
            .map(|command| Choice { insert: command.name.to_owned(), label: command.name.to_owned(), summary: command.summary.to_owned() })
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
        .map(|(_, title)| Choice { insert: format!("@{title}"), label: title.clone(), summary: String::new() })
        .collect();
    non_empty(typed.chars().count() + 1, choices)
}

fn non_empty(replaces: usize, choices: Vec<Choice>) -> Option<Completions> {
    (!choices.is_empty()).then_some(Completions { replaces, choices })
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
        assert_eq!(completions.choices[0].summary, "Start a new conversation");
    }

    #[test]
    fn a_partly_typed_command_lists_the_commands_it_starts() {
        assert_eq!(labels(complete("/co", &reports())), ["/compact", "/continue", "/copy"]);
        assert_eq!(labels(complete("/CO", &reports())), ["/compact", "/continue", "/copy"], "case is not significant");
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

    #[test]
    fn plain_text_has_no_completion() {
        assert_eq!(complete("hello there", &reports()), None);
        assert_eq!(complete("", &reports()), None);
    }
}
