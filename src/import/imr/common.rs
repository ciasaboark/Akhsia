//! Shared Cognos IMR parser helpers.

use regex::Regex;

/// Common printable labels that mark Impromptu layout metadata rather than user report text.
pub(super) const TITLE_STOP_WORDS: [&str; 8] = [
    "Times New Roman",
    "Arial",
    "General",
    "Text Frame",
    "Page Header",
    "Page Footer",
    "Report Body",
    "Column titles",
];

/// Returns printable string runs from binary stream bytes.
pub(super) fn printable_strings(bytes: &[u8], min_len: usize) -> Vec<String> {
    let mut strings = Vec::new();
    let mut current = Vec::new();
    for byte in bytes {
        if byte.is_ascii_graphic() || *byte == b' ' || *byte == b'\t' {
            current.push(*byte);
        } else {
            push_printable_string(&mut strings, &mut current, min_len);
        }
    }
    push_printable_string(&mut strings, &mut current, min_len);
    strings
}

/// Pushes one printable run if it is long enough.
fn push_printable_string(strings: &mut Vec<String>, current: &mut Vec<u8>, min_len: usize) {
    if current.len() >= min_len {
        strings.push(String::from_utf8_lossy(current).trim().to_string());
    }
    current.clear();
}

/// Finds one byte slice inside another.
pub(super) fn find_bytes(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

/// Reads one Pascal-style ASCII string from bytes.
pub(super) fn read_length_prefixed_ascii(
    contents_bytes: &[u8],
    position: usize,
) -> Option<(String, usize)> {
    let length = *contents_bytes.get(position)? as usize;
    if !(1..=64).contains(&length) {
        return None;
    }
    let end = position + 1 + length;
    let raw = contents_bytes.get(position + 1..end)?;
    if raw
        .iter()
        .any(|byte| !byte.is_ascii_graphic() && *byte != b' ')
    {
        return None;
    }
    Some((String::from_utf8_lossy(raw).to_string(), end))
}

/// Returns whether a line starts a SQL block.
pub(super) fn looks_like_sql_start(line: &str) -> bool {
    let lowered = line.to_ascii_lowercase();
    lowered.starts_with("select") || lowered.starts_with("with ")
}

/// Returns whether an SQL block starts at this byte position.
pub(super) fn looks_like_sql_start_at(contents_bytes: &[u8], position: usize) -> bool {
    let remaining = &contents_bytes[position..];
    for prefix in [
        b"SELECT".as_slice(),
        b"select".as_slice(),
        b"WITH ".as_slice(),
        b"with ".as_slice(),
    ] {
        if remaining.starts_with(prefix) {
            return true;
        }
    }
    false
}

/// Returns whether text has the minimum shape of a select query.
pub(super) fn contains_sql_signal(text: &str) -> bool {
    let lowered = text.to_ascii_lowercase();
    lowered.contains("select") && lowered.contains("from")
}

/// Returns whether a printable line looks like an Impromptu structure marker.
pub(super) fn looks_like_structural_record(line: &str) -> bool {
    if line.starts_with("At") && line.chars().nth(2).is_some_and(char::is_uppercase) {
        return true;
    }
    Regex::new(r"^D\d+\.\w+$")
        .expect("structural record regex should compile")
        .is_match(line)
        || matches!(
            line,
            "Arial" | "General" | "Times New Roman" | "Page Header" | "Page Footer"
        )
}

/// Returns whether a non-prompt binary record appears at this byte position.
pub(super) fn looks_like_binary_record_start(contents_bytes: &[u8], position: usize) -> bool {
    let prefix_end = contents_bytes.len().min(position + 24);
    let prefix = &contents_bytes[position..prefix_end];
    prefix.starts_with(b"At")
        || prefix.starts_with(b"\xff\xff\x00\x00")
        || prefix[..prefix.len().min(8)]
            .windows(2)
            .any(|window| window == b"At")
}

/// Returns whether a string is a file/catalog path rather than prompt text.
pub(super) fn looks_like_path_value(value: &str) -> bool {
    let trimmed = value.trim();
    trimmed.starts_with('\\')
        || trimmed.starts_with(".\\")
        || Regex::new(r"^[A-Za-z]:\\")
            .expect("windows path regex should compile")
            .is_match(trimmed)
}

/// Returns whether text is more likely to be SQL than prompt metadata.
pub(super) fn looks_like_sql_fragment(value: &str) -> bool {
    let trimmed = value.trim();
    let lowered = trimmed.to_ascii_lowercase();
    lowered.starts_with("select")
        || lowered.starts_with("from ")
        || lowered.starts_with("where ")
        || lowered.starts_with("left join ")
        || lowered.starts_with("right join ")
        || lowered.starts_with("inner join ")
        || lowered.starts_with("order by ")
        || lowered.starts_with("group by ")
        || lowered.contains('/')
        || lowered.contains("''")
}

/// Trims binary record punctuation from prompt strings.
pub(super) fn strip_prompt_noise(value: &str) -> String {
    Regex::new(r"^([0-9]{4}-[0-9]{2}-[0-9]{2})[A-Za-z]$")
        .expect("date regex should compile")
        .captures(value)
        .and_then(|captures| captures.get(1).map(|match_| match_.as_str().to_string()))
        .unwrap_or_else(|| {
            value
                .trim_end_matches(|character: char| {
                    "!\"#$%&'*+,-./:;<=>@[\\]^_`{|}~".contains(character)
                })
                .trim()
                .to_string()
        })
}

/// Deduplicates strings while preserving first occurrence.
pub(super) fn dedupe_preserving_order(values: Vec<String>) -> Vec<String> {
    let mut output = Vec::new();
    for value in values {
        if !output.contains(&value) {
            output.push(value);
        }
    }
    output
}
