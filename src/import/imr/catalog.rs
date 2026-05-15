//! Cognos IMR catalog-entry extraction.

use regex::Regex;

/// Extracts catalog-entry paths from printable Contents text.
pub(super) fn find_catalog_entries(contents_text: &str) -> Vec<String> {
    let mut entries = Vec::new();
    let catalog_regex = Regex::new(r"(\\[^\r\n]+)").expect("catalog regex should compile");
    for raw_line in contents_text.lines() {
        let line = raw_line.trim();
        if !line.contains('\\') {
            continue;
        }
        let Some(captures) = catalog_regex.captures(line) else {
            continue;
        };
        let Some(entry_match) = captures.get(1) else {
            continue;
        };
        let entry = entry_match
            .as_str()
            .trim()
            .trim_end_matches(|character: char| {
                "!\"#$%&'()*+,-./:;<=>@[\\]^_`{|}~ ".contains(character)
            })
            .to_string();
        if entry.len() < 3
            || matches!(entry.as_str(), "\\" | "\\\\" | "\\\\\\" | "\\50" | "\\0.")
            || !entry.chars().any(char::is_alphabetic)
            || catalog_entry_has_extension(&entry)
        {
            continue;
        }
        if !entries.contains(&entry) {
            entries.push(entry);
        }
    }
    entries.sort();
    entries
}

/// Returns whether the final catalog-entry segment looks like a filename.
fn catalog_entry_has_extension(entry: &str) -> bool {
    let tail = entry.rsplit('\\').next().unwrap_or_default().trim();
    Regex::new(r"^[^\\]+\.[A-Za-z0-9]{1,8}$")
        .expect("extension regex should compile")
        .is_match(tail)
}
