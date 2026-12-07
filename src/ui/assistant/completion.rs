//! The text that completes what is being typed in the composer: a command after `/`, or an open report after `@`.
//!
//! The completion is shown after the cursor in a dimmed colour, and Tab takes it. Commands and reports are completed by
//! the same rules, so that every command is completed the way a report reference is.

use crate::assistant::commands::COMMANDS;

/// The text that completes what is typed before the cursor, or `None` when there is nothing to complete. The
/// completion is the rest of a command's name or of a report's title, and is never empty.
pub(crate) fn suggest(before: &str, reports: &[(u64, String)]) -> Option<String> {
    if let Some(typed) = before.strip_prefix('/') {
        // A command is completed while its name is typed: nothing after a space can be part of it.
        if typed.contains(char::is_whitespace) {
            return None;
        }
        let typed = format!("/{typed}");
        return COMMANDS
            .iter()
            .find(|command| starts_with_ignoring_case(command.name, &typed) && command.name.chars().count() > typed.chars().count())
            .map(|command| rest_after(command.name, typed.chars().count()));
    }
    // A report is completed after an `@` that starts the message or follows a space.
    let at = before.rfind('@')?;
    let preceded_by_space = before[..at].chars().last().map_or(true, char::is_whitespace);
    if !preceded_by_space {
        return None;
    }
    let typed = &before[at + 1..];
    reports
        .iter()
        .find(|(_, title)| starts_with_ignoring_case(title, typed) && title.chars().count() > typed.chars().count())
        .map(|(_, title)| rest_after(title, typed.chars().count()))
}

fn starts_with_ignoring_case(whole: &str, start: &str) -> bool {
    whole.to_lowercase().starts_with(&start.to_lowercase())
}

/// What follows the first `count` characters of `text`.
fn rest_after(text: &str, count: usize) -> String {
    text.chars().skip(count).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reports() -> Vec<(u64, String)> {
        vec![(1, "Sales".into()), (2, "Stock levels".into())]
    }

    #[test]
    fn a_command_is_completed_from_its_start() {
        assert_eq!(suggest("/", &reports()), Some("new".to_owned()), "the first command that matches");
        assert_eq!(suggest("/co", &reports()), Some("mpact".to_owned()));
        assert_eq!(suggest("/CO", &reports()), Some("mpact".to_owned()), "case is not significant");
    }

    #[test]
    fn a_finished_command_or_one_that_matches_nothing_has_no_completion() {
        assert_eq!(suggest("/new", &reports()), None, "already the whole name");
        assert_eq!(suggest("/zzz", &reports()), None);
        assert_eq!(suggest("/new ", &reports()), None, "the name is over once a space is typed");
    }

    #[test]
    fn a_report_is_completed_after_an_at_sign_that_starts_a_word() {
        assert_eq!(suggest("@Sa", &reports()), Some("les".to_owned()));
        assert_eq!(suggest("add a total to @st", &reports()), Some("ock levels".to_owned()));
        assert_eq!(suggest("@", &reports()), Some("Sales".to_owned()), "the first open report");
    }

    #[test]
    fn an_at_sign_inside_a_word_is_not_a_reference() {
        assert_eq!(suggest("mail@Sa", &reports()), None);
    }

    #[test]
    fn nothing_is_completed_for_a_report_that_is_not_open() {
        assert_eq!(suggest("@Zed", &reports()), None);
        assert_eq!(suggest("@Sales", &reports()), None, "the title is already typed");
    }

    #[test]
    fn plain_text_has_no_completion() {
        assert_eq!(suggest("hello there", &reports()), None);
        assert_eq!(suggest("", &reports()), None);
    }
}
