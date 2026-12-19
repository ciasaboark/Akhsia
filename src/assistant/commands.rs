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
pub(crate) const COMMANDS: [Command; 14] = [
    Command { name: "/new", summary: "Start a new chat" },
    Command { name: "/model", summary: "Choose the model" },
    Command { name: "/connection", summary: "Choose the connection" },
    Command { name: "/reasoning", summary: "Choose the reasoning level" },
    Command { name: "/thinking", summary: "Show or hide the model's thinking" },
    Command { name: "/compact", summary: "Compact the current conversation" },
    Command { name: "/stop", summary: "Stop the current turn immediately" },
    Command { name: "/retry", summary: "Resend the last message" },
    Command { name: "/continue", summary: "Go on past the call limit" },
    Command { name: "/reports", summary: "List the open reports" },
    Command { name: "/usage", summary: "Show the tokens used today and this month" },
    Command { name: "/revoke", summary: "Forget every remembered approval" },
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

/// An open report as its mentions and listings name it: its id, its title, and its file when it has been saved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct OpenReport {
    pub(crate) id: u64,
    pub(crate) title: String,
    pub(crate) file: Option<std::path::PathBuf>,
}

/// The longest a path is shown before its middle is cut short.
const SHOWN_PATH_CHARS: usize = 44;

/// The label each open report is named by, in the order given. A report is named by its title. Where reports share a
/// title, the file name is added to each; where the file names are shared too, the path is added instead, with the
/// middle of a long one cut short. A report that has not been saved has no file, and is named "not saved". A label
/// that is still shared is given the report's id, so that every label is different.
pub(crate) fn mention_labels(reports: &[OpenReport]) -> Vec<(u64, String)> {
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(std::path::PathBuf::from);
    let mut labels: Vec<String> = reports
        .iter()
        .map(|report| {
            let sharing: Vec<&OpenReport> = reports.iter().filter(|other| other.title == report.title).collect();
            if sharing.len() == 1 {
                return report.title.clone();
            }
            let file_names: Vec<String> = sharing.iter().map(|other| file_name_of(other)).collect();
            let names_are_unique = file_names.iter().enumerate().all(|(index, name)| !file_names[..index].contains(name));
            let detail = if names_are_unique { file_name_of(report) } else { shown_path(report, home.as_deref()) };
            format!("{} ({detail})", report.title)
        })
        .collect();
    // A label still shared between reports is given the report's id.
    let shared: Vec<bool> = labels.iter().map(|label| labels.iter().filter(|other| *other == label).count() > 1).collect();
    for (index, label) in labels.iter_mut().enumerate() {
        if shared[index] {
            *label = format!("{} (#{})", reports[index].title, reports[index].id);
        }
    }
    reports.iter().zip(labels).map(|(report, label)| (report.id, label)).collect()
}

/// The file name of a report, or "not saved" when it has no file.
fn file_name_of(report: &OpenReport) -> String {
    match report.file.as_ref().and_then(|file| file.file_name()) {
        Some(name) => name.to_string_lossy().into_owned(),
        None => "not saved".to_owned(),
    }
}

/// The path of a report as it is shown: as the platform writes it, with the home folder as `~`, and its middle cut
/// short when it is long. "not saved" when it has no file.
fn shown_path(report: &OpenReport, home: Option<&std::path::Path>) -> String {
    let Some(file) = report.file.as_ref() else { return "not saved".to_owned() };
    let file = crate::platform::simplify_path(file);
    let text = match home.and_then(|home| file.strip_prefix(home).ok()) {
        Some(rest) if rest.as_os_str().is_empty() => "~".to_owned(),
        Some(rest) => format!("~{}{}", std::path::MAIN_SEPARATOR, rest.display()),
        None => file.display().to_string(),
    };
    shorten_middle(&text, SHOWN_PATH_CHARS)
}

/// The text with its middle replaced by "..." when it is longer than `max` characters, keeping its start and its end.
fn shorten_middle(text: &str, max: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= max {
        return text.to_owned();
    }
    let keep = max.saturating_sub(3);
    let head = keep * 2 / 5;
    let tail = keep - head;
    let start: String = chars[..head].iter().collect();
    let end: String = chars[chars.len() - tail..].iter().collect();
    format!("{start}...{end}")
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

#[cfg(test)]
mod label_tests {
    use super::*;
    use std::path::PathBuf;

    fn report(id: u64, title: &str, file: Option<&str>) -> OpenReport {
        OpenReport { id, title: title.to_owned(), file: file.map(PathBuf::from) }
    }

    fn labels(reports: &[OpenReport]) -> Vec<String> {
        mention_labels(reports).into_iter().map(|(_, label)| label).collect()
    }

    #[test]
    fn a_title_that_is_not_shared_is_the_label() {
        assert_eq!(labels(&[report(1, "Sales", Some("/r/sales.akh")), report(2, "Stock", None)]), ["Sales", "Stock"]);
    }

    #[test]
    fn shared_titles_get_their_file_names() {
        let reports = [report(1, "Report 1", Some("/home/u/Reports/report1.akh")), report(2, "Report 1", Some("/home/u/Downloads/test.akh"))];
        assert_eq!(labels(&reports), ["Report 1 (report1.akh)", "Report 1 (test.akh)"]);
    }

    #[test]
    fn shared_file_names_get_their_paths_with_the_home_folder_as_a_tilde() {
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let Some(home) = home else { return };
        let reports = [
            report(1, "Report 1", Some(home.join("Reports").join("report1.akh").to_str().unwrap())),
            report(2, "Report 1", Some(home.join("Downloads").join("report1.akh").to_str().unwrap())),
        ];
        let sep = std::path::MAIN_SEPARATOR;
        assert_eq!(labels(&reports), [format!("Report 1 (~{sep}Reports{sep}report1.akh)"), format!("Report 1 (~{sep}Downloads{sep}report1.akh)")]);
    }

    #[test]
    fn an_unsaved_report_is_named_not_saved_and_still_shared_titles_get_ids() {
        let mixed = [report(1, "A", Some("/x/a.akh")), report(2, "A", None)];
        assert_eq!(labels(&mixed), ["A (a.akh)", "A (not saved)"]);
        let both_unsaved = [report(3, "A", None), report(4, "A", None)];
        assert_eq!(labels(&both_unsaved), ["A (#3)", "A (#4)"]);
    }

    #[test]
    fn a_label_resolves_to_its_own_report_when_titles_are_shared() {
        let reports = [report(1, "Report 1", Some("/x/report1.akh")), report(2, "Report 1", Some("/x/test.akh"))];
        let labels = mention_labels(&reports);
        assert_eq!(
            resolve_mentions("compare @Report 1 (test.akh) with @Report 1 (report1.akh)", &labels),
            "compare \"Report 1 (test.akh)\" (report id 2) with \"Report 1 (report1.akh)\" (report id 1)"
        );
    }

    #[test]
    fn a_long_path_keeps_its_start_and_end_with_the_middle_cut_short() {
        let text = "/home/someone/a/very/long/folder/name/that/goes/on/report.akh";
        let short = shorten_middle(text, 30);
        assert_eq!(short.chars().count(), 30);
        assert!(short.starts_with("/home/") && short.ends_with("/report.akh") && short.contains("..."));
        assert_eq!(shorten_middle("short.akh", 30), "short.akh");
    }
}
