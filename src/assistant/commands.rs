//! The commands that the composer understands, and the `@` references to open reports in a message.
//!
//! A command is a message that is only a command name, such as `/new`. Commands are completed as they are typed, the
//! same way report references are, and are carried out instead of being sent.

/// A command of the composer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Command {
    /// The name as it is typed, with its slash.
    pub(crate) name: &'static str,
    /// What it does, in a few words.
    pub(crate) summary: &'static str,
}

/// Every command, in the order they are offered and listed.
pub(crate) const COMMANDS: [Command; 8] = [
    Command { name: "/new", summary: "Start a new conversation" },
    Command { name: "/compact", summary: "Shorten the conversation now, keeping its latest turns" },
    Command { name: "/stop", summary: "Stop the response that is being written" },
    Command { name: "/retry", summary: "Send the last message again" },
    Command { name: "/continue", summary: "Carry on after the assistant stopped at its call limit" },
    Command { name: "/reports", summary: "List the open reports" },
    Command { name: "/copy", summary: "Copy the last reply" },
    Command { name: "/help", summary: "List the commands" },
];

/// The command that a message is, when it is exactly one command.
pub(crate) fn parse(text: &str) -> Option<&'static Command> {
    let text = text.trim();
    COMMANDS.iter().find(|command| command.name == text)
}

/// Rewrites each `@` mention of an open report, the `@` and the report's title, to the title with the report's id, so
/// that the assistant knows which report is meant. Longer titles are matched first, so that one title that starts with
/// another is not cut short. A mention must start the message or follow a space, and end at a word boundary.
pub(crate) fn resolve_mentions(text: &str, reports: &[(u64, String)]) -> String {
    let mut titles: Vec<&(u64, String)> = reports.iter().filter(|(_, title)| !title.trim().is_empty()).collect();
    titles.sort_by_key(|(_, title)| std::cmp::Reverse(title.len()));
    let mut text = text.to_owned();
    for (id, title) in titles {
        let mention = format!("@{title}");
        let mut result = String::with_capacity(text.len());
        let mut rest = text.as_str();
        while let Some(at) = rest.find(&mention) {
            // The character before the mention: in the text still to be scanned, or else the text already written.
            let before_ok = match rest[..at].chars().last() {
                Some(before) => before.is_whitespace(),
                None => result.chars().last().map_or(true, char::is_whitespace),
            };
            let after = &rest[at + mention.len()..];
            let after_ok = after.chars().next().map_or(true, |next| !next.is_alphanumeric());
            if before_ok && after_ok {
                result.push_str(&rest[..at]);
                result.push_str(&format!("\"{title}\" (report id {id})"));
            } else {
                result.push_str(&rest[..at + mention.len()]);
            }
            rest = after;
        }
        result.push_str(rest);
        text = result;
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reports() -> Vec<(u64, String)> {
        vec![(1, "Sales".into()), (2, "Sales by region".into()), (3, "Stock".into())]
    }

    #[test]
    fn a_message_that_is_exactly_a_command_is_that_command() {
        assert_eq!(parse("/new").map(|command| command.name), Some("/new"));
        assert_eq!(parse("  /compact \n").map(|command| command.name), Some("/compact"));
        assert_eq!(parse("/new please"), None, "a command with more in the message is sent as it is");
        assert_eq!(parse("/unknown"), None);
        assert_eq!(parse(""), None);
    }

    #[test]
    fn every_command_name_starts_with_a_slash_and_is_listed_once() {
        let mut names: Vec<&str> = COMMANDS.iter().map(|command| command.name).collect();
        assert!(names.iter().all(|name| name.starts_with('/') && !name.contains(char::is_whitespace)));
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), COMMANDS.len());
    }

    #[test]
    fn a_mention_becomes_the_title_and_the_report_id() {
        assert_eq!(resolve_mentions("add a total to @Stock", &reports()), "add a total to \"Stock\" (report id 3)");
        assert_eq!(resolve_mentions("@Stock is low", &reports()), "\"Stock\" (report id 3) is low");
    }

    #[test]
    fn the_longest_title_wins_when_titles_share_a_start() {
        assert_eq!(resolve_mentions("compare @Sales by region", &reports()), "compare \"Sales by region\" (report id 2)");
        assert_eq!(resolve_mentions("@Sales", &reports()), "\"Sales\" (report id 1)");
    }

    #[test]
    fn text_that_only_looks_like_a_mention_is_left_alone() {
        assert_eq!(resolve_mentions("mail@Stock.example", &reports()), "mail@Stock.example");
        assert_eq!(resolve_mentions("@Stockpile", &reports()), "@Stockpile", "a longer word is not the report");
        assert_eq!(resolve_mentions("@Unknown", &reports()), "@Unknown");
    }

    #[test]
    fn a_resolved_mention_is_not_resolved_again() {
        let once = resolve_mentions("@Stock and @Sales", &reports());
        assert_eq!(resolve_mentions(&once, &reports()), once);
    }
}
