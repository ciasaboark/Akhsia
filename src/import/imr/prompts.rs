//! Cognos IMR prompt extraction.

use regex::Regex;

use crate::import::ImportedPrompt;
use crate::import::imr::common::{
    find_bytes, looks_like_binary_record_start, looks_like_path_value, looks_like_sql_fragment,
    looks_like_sql_start_at, looks_like_structural_record, read_length_prefixed_ascii,
    strip_prompt_noise,
};

/// Extracts prompt definitions from text and bytes.
pub(super) fn find_prompts(contents_text: &str, contents_bytes: &[u8]) -> Vec<ImportedPrompt> {
    let mut prompts = find_prompts_from_bytes(contents_bytes);
    prompts.extend(find_prompts_from_text(contents_text));
    dedupe_prompts(prompts)
}

/// Correlates prompt definitions with placeholder slots found in SQL regions.
pub(super) fn assign_prompt_slots(prompts: &mut [ImportedPrompt], sql_regions: &[Vec<u8>]) {
    let markers = prompt_markers_from_sql_regions(sql_regions);
    for (prompt, marker) in prompts.iter_mut().zip(markers) {
        prompt.sql_token = Some(marker);
    }
}

/// Extracts unique binary prompt markers in deterministic Cognos slot order.
fn prompt_markers_from_sql_regions(sql_regions: &[Vec<u8>]) -> Vec<String> {
    let mut markers = Vec::<(u8, u8)>::new();
    for region in sql_regions {
        for window in region.windows(6) {
            if window[0] == 0x29 && window[1] == 0x00 && window[3] == 0x80 && window[5] == 0x00 {
                let marker = (window[2], window[4]);
                if !markers.contains(&marker) {
                    markers.push(marker);
                }
            }
        }
    }
    markers.sort_unstable();
    markers
        .into_iter()
        .map(|(group, slot)| format!("%prompt_{group:02x}_{slot:02x}%"))
        .collect()
}

/// Extracts prompt definitions directly from raw prompt records.
fn find_prompts_from_bytes(contents_bytes: &[u8]) -> Vec<ImportedPrompt> {
    let mut prompts = Vec::new();
    prompts.extend(parse_prompt_sections(
        contents_bytes,
        b"AtTypeInPrompt",
        PromptRecordKind::TypeIn,
    ));
    prompts.extend(parse_prompt_sections(
        contents_bytes,
        b"AtCatalogPickListPrompt",
        PromptRecordKind::CatalogPicklist,
    ));
    prompts.extend(parse_prompt_sections(
        contents_bytes,
        b"AtReportPickListPrompt",
        PromptRecordKind::ReportPicklist,
    ));
    prompts.extend(parse_prompt_sections(
        contents_bytes,
        b"AtFilePickListPrompt",
        PromptRecordKind::FilePicklist,
    ));
    prompts
}

/// Identifies the prompt record family being scanned.
#[derive(Clone, Copy)]
enum PromptRecordKind {
    /// User types the prompt value.
    TypeIn,
    /// Cognos builds a picklist from a catalog column.
    CatalogPicklist,
    /// Cognos stores picklist values in the report.
    ReportPicklist,
    /// Cognos loads picklist values from a file.
    FilePicklist,
}

impl PromptRecordKind {
    /// Returns the user-facing source name for this Cognos prompt family.
    fn source_label(self) -> &'static str {
        match self {
            Self::TypeIn => "Type-in prompt",
            Self::CatalogPicklist => "Catalog picklist",
            Self::ReportPicklist => "Report picklist",
            Self::FilePicklist => "File picklist",
        }
    }
}

/// Extracts prompt records after one Cognos prompt marker.
fn parse_prompt_sections(
    contents_bytes: &[u8],
    marker: &[u8],
    record_kind: PromptRecordKind,
) -> Vec<ImportedPrompt> {
    let mut prompts = Vec::new();
    let mut search_from = 0;
    while let Some(offset) = find_bytes(&contents_bytes[search_from..], marker) {
        let marker_index = search_from + offset;
        let section_start = marker_index + marker.len();
        let section_end = find_prompt_section_end(contents_bytes, section_start);
        let mut position = section_start;
        while position < section_end {
            if let Some((prompt, next_position)) =
                parse_length_prefixed_prompt_at(contents_bytes, position, section_end, record_kind)
            {
                prompts.push(prompt);
                position = next_position.max(position + 1);
            } else {
                position += 1;
            }
        }
        search_from = section_start;
    }
    prompts
}

/// Parses one length-prefixed prompt record.
fn parse_length_prefixed_prompt_at(
    contents_bytes: &[u8],
    position: usize,
    section_end: usize,
    record_kind: PromptRecordKind,
) -> Option<(ImportedPrompt, usize)> {
    let (name, cursor) = read_length_prefixed_ascii(contents_bytes, position)?;
    let (label, cursor) = read_length_prefixed_ascii(contents_bytes, cursor)?;
    if !looks_like_prompt_name(&name) || !looks_like_prompt_label(&label) {
        return None;
    }
    if cursor > section_end {
        return None;
    }
    let boundary = find_prompt_record_boundary(contents_bytes, cursor, section_end);
    if boundary.record_end < cursor {
        return None;
    }
    let record_body = &contents_bytes[cursor..boundary.record_end];
    let value = extract_prompt_value_from_record(record_body, &name, &label);
    let prompt_type = infer_prompt_type(value.as_deref(), Some(record_body));
    let record_text = length_prefixed_strings(record_body)
        .into_iter()
        .map(|value| strip_prompt_noise(&value))
        .filter(|value| !value.is_empty() && value != &name && value != &label)
        .collect::<Vec<_>>();
    Some((
        ImportedPrompt {
            name,
            label,
            value,
            prompt_type,
            database_type: None,
            source_kind: Some(record_kind.source_label().to_string()),
            source_path: extract_prompt_source_path(record_kind, &record_text),
            sort_order: None,
            sql_token: None,
            import_warning: None,
        },
        boundary.next_position,
    ))
}

/// Stores the end of one prompt record and start of the next one.
struct PromptBoundary {
    /// Exclusive end of the current prompt record.
    record_end: usize,
    /// Start offset for the next parser attempt.
    next_position: usize,
}

/// Finds a plausible boundary for one prompt record.
fn find_prompt_record_boundary(
    contents_bytes: &[u8],
    position: usize,
    section_end: usize,
) -> PromptBoundary {
    let bounded_end = contents_bytes.len().min(section_end);
    let mut index = position;
    while index < bounded_end {
        if looks_like_sql_start_at(contents_bytes, index)
            || looks_like_binary_record_start(contents_bytes, index)
        {
            return PromptBoundary {
                record_end: index,
                next_position: index,
            };
        }

        if index + 3 < bounded_end
            && contents_bytes[index + 1] == 0x80
            && contents_bytes[index + 3] == 0x80
        {
            let next_position = index + 4;
            if next_position >= bounded_end
                || looks_like_length_prefixed_prompt_start(contents_bytes, next_position)
                || looks_like_binary_record_start(contents_bytes, next_position)
                || looks_like_sql_start_at(contents_bytes, next_position)
            {
                return PromptBoundary {
                    record_end: index,
                    next_position,
                };
            }
        }

        if index > position && looks_like_length_prefixed_prompt_start(contents_bytes, index) {
            return PromptBoundary {
                record_end: index,
                next_position: index,
            };
        }

        index += 1;
    }

    PromptBoundary {
        record_end: bounded_end,
        next_position: bounded_end,
    }
}

/// Finds the byte offset where a prompt section definitely stops.
fn find_prompt_section_end(contents_bytes: &[u8], section_start: usize) -> usize {
    let mut candidates = Vec::new();
    for marker in [b"AtFormObj".as_slice(), b"AtFormFr".as_slice()] {
        if let Some(offset) = find_bytes(&contents_bytes[section_start..], marker) {
            candidates.push(section_start + offset);
        }
    }

    let mut index = section_start;
    while index < contents_bytes.len() {
        if looks_like_sql_start_at(contents_bytes, index) {
            candidates.push(index);
            break;
        }
        index += 1;
    }

    candidates
        .into_iter()
        .filter(|candidate| *candidate > section_start)
        .min()
        .unwrap_or(contents_bytes.len())
}

/// Returns whether another prompt record appears at this byte position.
fn looks_like_length_prefixed_prompt_start(contents_bytes: &[u8], position: usize) -> bool {
    let Some((name, cursor)) = read_length_prefixed_ascii(contents_bytes, position) else {
        return false;
    };
    let Some((label, _)) = read_length_prefixed_ascii(contents_bytes, cursor) else {
        return false;
    };
    looks_like_prompt_name(&name) && looks_like_prompt_label(&label)
}

/// Extracts a default prompt value from one prompt record body.
fn extract_prompt_value_from_record(
    record_bytes: &[u8],
    name: &str,
    label: &str,
) -> Option<String> {
    let mut candidates = Vec::new();
    let mut index = 0;
    while index < record_bytes.len() {
        let Some((text, next_index)) = read_length_prefixed_ascii(record_bytes, index) else {
            index += 1;
            continue;
        };
        let cleaned = strip_prompt_noise(&text);
        if !cleaned.is_empty()
            && cleaned != name
            && cleaned != label
            && looks_like_prompt_value(&cleaned)
        {
            candidates.push(cleaned);
        }
        index = next_index;
    }
    candidates.pop()
}

/// Reads all length-prefixed text fragments from a prompt record body.
fn length_prefixed_strings(record_bytes: &[u8]) -> Vec<String> {
    let mut strings = Vec::new();
    let mut index = 0;
    while index < record_bytes.len() {
        let Some((text, next_index)) = read_length_prefixed_ascii(record_bytes, index) else {
            index += 1;
            continue;
        };
        strings.push(text);
        index = next_index;
    }
    strings
}

/// Extracts the file or catalog source path attached to a picklist prompt.
fn extract_prompt_source_path(
    record_kind: PromptRecordKind,
    record_text: &[String],
) -> Option<String> {
    match record_kind {
        PromptRecordKind::FilePicklist => record_text
            .iter()
            .filter(|value| looks_like_absolute_windows_file(value))
            .find(|value| !value.to_ascii_lowercase().ends_with(".imr"))
            .cloned()
            .or_else(|| {
                record_text
                    .iter()
                    .find(|value| looks_like_absolute_windows_file(value))
                    .cloned()
            })
            .or_else(|| {
                record_text
                    .iter()
                    .find_map(|value| extract_embedded_windows_file_path(value))
            }),
        PromptRecordKind::CatalogPicklist => record_text
            .iter()
            .find(|value| looks_like_catalog_path(value))
            .cloned(),
        PromptRecordKind::TypeIn | PromptRecordKind::ReportPicklist => None,
    }
}

/// Returns whether a string looks like an absolute Windows file path.
fn looks_like_absolute_windows_file(value: &str) -> bool {
    Regex::new(r"^[A-Za-z]:\\.+\.[A-Za-z0-9]{1,8}$")
        .expect("windows file regex should compile")
        .is_match(value.trim())
}

/// Extracts an embedded absolute Windows file path from a compact text value.
fn extract_embedded_windows_file_path(value: &str) -> Option<String> {
    let search_value = value
        .find(".imr-")
        .map(|index| &value[index + ".imr-".len()..])
        .unwrap_or(value);
    Regex::new(r"[A-Za-z]:\\[^,]+?\.[A-Za-z0-9]{1,8}")
        .expect("embedded windows file regex should compile")
        .find(search_value)
        .map(|match_| match_.as_str().to_string())
}

/// Returns whether a string looks like a Cognos catalog path.
fn looks_like_catalog_path(value: &str) -> bool {
    let trimmed = value.trim();
    trimmed.starts_with('\\')
        && trimmed.matches('\\').count() >= 2
        && !catalog_path_has_extension(trimmed)
}

/// Returns whether the final catalog path segment looks like a filename.
fn catalog_path_has_extension(value: &str) -> bool {
    let tail = value.rsplit('\\').next().unwrap_or_default();
    Regex::new(r"^[^\\]+\.[A-Za-z0-9]{1,8}$")
        .expect("catalog extension regex should compile")
        .is_match(tail)
}

/// Fallback prompt extraction from printable text.
fn find_prompts_from_text(contents_text: &str) -> Vec<ImportedPrompt> {
    let lines: Vec<_> = contents_text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    let mut prompts = Vec::new();
    let mut index = 0;
    while index < lines.len() {
        let Some(record_kind) = prompt_record_kind_for_marker(lines[index]) else {
            index += 1;
            continue;
        };
        index += 1;

        parse_text_prompt_section(&lines, &mut index, record_kind, &mut prompts);
    }
    prompts
}

/// Parses one printable prompt section after an At*Prompt marker.
fn parse_text_prompt_section(
    lines: &[&str],
    index: &mut usize,
    record_kind: PromptRecordKind,
    prompts: &mut Vec<ImportedPrompt>,
) {
    while *index < lines.len() {
        if prompt_record_kind_for_marker(lines[*index]).is_some()
            || looks_like_prompt_terminator(lines[*index])
        {
            break;
        }

        if let Some((name, label)) = split_compact_prompt_line(lines[*index]) {
            *index += 1;
            let value = lines
                .get(*index)
                .copied()
                .filter(|value| looks_like_prompt_value(value))
                .map(strip_prompt_noise);
            if value.is_some() {
                *index += 1;
            }
            let source_path = extract_text_source_path(lines, index, record_kind);
            prompts.push(build_text_prompt(
                name,
                label,
                value,
                record_kind,
                source_path,
            ));
            continue;
        }

        if *index + 1 >= lines.len() {
            break;
        }
        if looks_like_prompt_terminator(lines[*index]) {
            break;
        }
        let name = lines[*index];
        let label = lines[*index + 1];
        if !looks_like_prompt_name(name) || !looks_like_prompt_label(label) {
            *index += 1;
            continue;
        }
        let value = lines
            .get(*index + 2)
            .copied()
            .filter(|value| looks_like_prompt_value(value))
            .map(strip_prompt_noise);
        *index += if value.is_some() { 3 } else { 2 };
        let source_path = extract_text_source_path(lines, index, record_kind);
        prompts.push(build_text_prompt(
            strip_prompt_noise(name),
            strip_prompt_noise(label),
            value,
            record_kind,
            source_path,
        ));
    }
}

/// Converts a printable prompt marker to its record family.
fn prompt_record_kind_for_marker(line: &str) -> Option<PromptRecordKind> {
    match line {
        "AtTypeInPrompt" => Some(PromptRecordKind::TypeIn),
        "AtCatalogPickListPrompt" => Some(PromptRecordKind::CatalogPicklist),
        "AtReportPickListPrompt" => Some(PromptRecordKind::ReportPicklist),
        "AtFilePickListPrompt" => Some(PromptRecordKind::FilePicklist),
        _ => None,
    }
}

/// Creates an ImportedPrompt found through the printable fallback parser.
fn build_text_prompt(
    name: String,
    label: String,
    value: Option<String>,
    record_kind: PromptRecordKind,
    source_path: Option<String>,
) -> ImportedPrompt {
    let prompt_type = infer_prompt_type(value.as_deref(), None);
    ImportedPrompt {
        name,
        label,
        value,
        prompt_type,
        database_type: None,
        source_kind: Some(record_kind.source_label().to_string()),
        source_path,
        sort_order: None,
        sql_token: None,
        import_warning: None,
    }
}

/// Extracts file/catalog path lines following a printable fallback prompt.
fn extract_text_source_path(
    lines: &[&str],
    index: &mut usize,
    record_kind: PromptRecordKind,
) -> Option<String> {
    match record_kind {
        PromptRecordKind::FilePicklist => {
            let mut found = None;
            while *index < lines.len() {
                let line = lines[*index];
                if let Some(path) = extract_embedded_windows_file_path(line)
                    .filter(|path| !path.to_ascii_lowercase().ends_with(".imr"))
                    .or_else(|| {
                        looks_like_absolute_windows_file(line)
                            .then(|| strip_prompt_noise(line))
                            .filter(|path| !path.to_ascii_lowercase().ends_with(".imr"))
                    })
                {
                    if found.is_none() {
                        found = Some(path);
                    }
                    *index += 1;
                    continue;
                }
                if prompt_record_kind_for_marker(line).is_some()
                    || looks_like_prompt_terminator(line)
                    || split_compact_prompt_line(line).is_some()
                    || (looks_like_prompt_name(line)
                        && lines
                            .get(*index + 1)
                            .is_some_and(|label| looks_like_prompt_label(label)))
                {
                    break;
                }
                *index += 1;
            }
            found
        }
        PromptRecordKind::CatalogPicklist => {
            let mut found = None;
            while *index < lines.len() {
                let line = lines[*index];
                if prompt_record_kind_for_marker(line).is_some()
                    || looks_like_prompt_terminator(line)
                    || split_compact_prompt_line(line).is_some()
                    || (looks_like_prompt_name(line)
                        && lines
                            .get(*index + 1)
                            .is_some_and(|label| looks_like_prompt_label(label)))
                {
                    break;
                }
                if found.is_none() && looks_like_catalog_path(line) {
                    found = Some(strip_prompt_noise(line));
                }
                *index += 1;
            }
            found
        }
        PromptRecordKind::TypeIn | PromptRecordKind::ReportPicklist => None,
    }
}

/// Splits compact printable prompt rows shaped like `name<length-byte>label`.
fn split_compact_prompt_line(line: &str) -> Option<(String, String)> {
    let trimmed = line.trim();
    if let Some(captures) =
        Regex::new(r"^([A-Za-z_][A-Za-z0-9_-]{0,63})(?:[^\sA-Za-z0-9_]|[0-9A-Z])([A-Z].+)$")
            .expect("compact prompt regex should compile")
            .captures(trimmed)
    {
        let name = captures.get(1)?.as_str();
        let label = captures.get(2)?.as_str();
        if looks_like_prompt_name(name) && label.contains(' ') && looks_like_prompt_label(label) {
            return Some((strip_prompt_noise(name), strip_prompt_noise(label)));
        }
    }

    for (index, separator) in trimmed.char_indices().skip(1) {
        let next_index = index + separator.len_utf8();
        let Some(next_character) = trimmed[next_index..].chars().next() else {
            continue;
        };
        let can_split = (!separator.is_ascii_alphanumeric()
            && separator != '_'
            && (!separator.is_whitespace()
                || (trimmed[..index].ends_with('_') && next_character.is_ascii_uppercase())))
            || (separator.is_ascii_digit() && next_character.is_ascii_uppercase())
            || (separator.is_ascii_uppercase() && next_character.is_ascii_uppercase());
        if !can_split {
            continue;
        }
        let name = &trimmed[..index];
        let label = &trimmed[next_index..];
        if looks_like_prompt_name(name)
            && !looks_like_path_value(label)
            && !looks_like_sql_fragment(label)
            && label.contains(' ')
            && label.chars().any(char::is_alphabetic)
        {
            return Some((strip_prompt_noise(name), strip_prompt_noise(label)));
        }
    }
    None
}

/// Returns whether one string looks like a prompt name.
fn looks_like_prompt_name(value: &str) -> bool {
    !value.starts_with("At")
        && !value.to_ascii_lowercase().contains("prompt")
        && !looks_like_path_value(value)
        && !looks_like_sql_fragment(value)
        && value.len() >= 2
        && value.len() <= 40
        && value
            .chars()
            .next()
            .is_some_and(|character| character.is_ascii_alphabetic() || character == '_')
        && value.chars().any(char::is_alphabetic)
}

/// Returns whether one string looks like a prompt label.
fn looks_like_prompt_label(value: &str) -> bool {
    !value.starts_with("At")
        && !looks_like_path_value(value)
        && !looks_like_sql_fragment(value)
        && (value.contains(' ')
            || [
                "?", "Date", "Type", "optional", "blank", "all", "Time", "Number", "ID",
            ]
            .iter()
            .any(|token| value.contains(token)))
}

/// Returns whether one string looks like a stored prompt value.
fn looks_like_prompt_value(value: &str) -> bool {
    if value.starts_with("At") || looks_like_structural_record(value) || value.len() > 80 {
        return false;
    }
    Regex::new(
        r"^[0-9]{4}-[0-9]{2}-[0-9]{2}(?: [0-9]{2}:[0-9]{2}:[0-9]{2}(?:\.[0-9]{1,6})?)?[A-Za-z]?$|^[0-9]{1,2}/[0-9]{1,2}/[0-9]{4}(?: [0-9]{1,2}:[0-9]{2}:[0-9]{2})?$|^[0-9]{1,2}:[0-9]{2}:[0-9]{2}(?:\.[0-9]{1,6})?$|^[0-9]{3} [0-9]{2}:[0-9]{2}:[0-9]{2}(?:\.[0-9]{1,6})?$|^[0-9]+[A-Za-z]?$",
    )
    .expect("prompt value regex should compile")
    .is_match(value)
}

/// Returns whether prompt scanning has reached another record section.
fn looks_like_prompt_terminator(value: &str) -> bool {
    let lowered = value.to_ascii_lowercase();
    value.starts_with("At")
        || matches!(value, "New Expression" | "AtFormObj" | "AtFormFr")
        || [
            "select",
            "with ",
            "from ",
            "where ",
            "left join ",
            "order by ",
        ]
        .iter()
        .any(|prefix| lowered.starts_with(prefix))
}

/// Infers a prompt type from structured Cognos bytes and optional default value.
pub(super) fn infer_prompt_type(value: Option<&str>, record_body: Option<&[u8]>) -> String {
    if let Some(prompt_type) = record_body.and_then(infer_prompt_type_from_record_body) {
        return prompt_type.to_string();
    }

    /*
     * Prompt names and descriptions are free-form user-entered text in Cognos,
     * so they are intentionally excluded from data-type inference. A default
     * value is still useful because it is stored as data, not prose.
     */
    if value.is_some_and(|value| {
        Regex::new(r"^[0-9]{4}-[0-9]{2}-[0-9]{2} [0-9]{1,2}:[0-9]{2}:[0-9]{2}(?:\.[0-9]{1,6})?$")
            .expect("datetime regex should compile")
            .is_match(value)
    }) {
        String::from("datetime")
    } else if value.is_some_and(|value| {
        Regex::new(r"^[0-9]{1,2}:[0-9]{2}:[0-9]{2}(?:\.[0-9]{1,6})?$")
            .expect("time regex should compile")
            .is_match(value)
    }) {
        String::from("time")
    } else if value.is_some_and(|value| {
        Regex::new(r"^[0-9]{3} [0-9]{2}:[0-9]{2}:[0-9]{2}(?:\.[0-9]{1,6})?$")
            .expect("interval regex should compile")
            .is_match(value)
    }) {
        String::from("interval")
    } else if value.is_some_and(|value| {
        Regex::new(r"^[0-9]{4}-[0-9]{2}-[0-9]{2}[A-Za-z]?$|^[0-9]{1,2}/[0-9]{1,2}/[0-9]{4}$")
            .expect("date regex should compile")
            .is_match(value)
    }) {
        String::from("date")
    } else if value.is_some_and(|value| value.chars().all(|character| character.is_ascii_digit())) {
        String::from("number")
    } else if value.is_some() {
        String::from("string")
    } else {
        String::from("unknown")
    }
}

/// Infers Cognos prompt data type from the binary config after name/label.
fn infer_prompt_type_from_record_body(record_body: &[u8]) -> Option<&'static str> {
    /*
     * The prompt stress report shows a stable leading data-type code:
     * 00 02 number, 00 03 string, 00 04 date, 00 05 time,
     * 00 06 datetime, 00 07 interval. Limit the scan to the first few bytes
     * so file/catalog paths and default values later in the record cannot
     * produce false matches.
     */
    for window in record_body[..record_body.len().min(8)].windows(2) {
        if window[0] != 0x00 {
            continue;
        }
        return match window[1] {
            0x02 => Some("number"),
            0x03 => Some("string"),
            0x04 => Some("date"),
            0x05 => Some("time"),
            0x06 => Some("datetime"),
            0x07 => Some("interval"),
            _ => continue,
        };
    }
    None
}

/// Deduplicates prompts while preserving first occurrence.
fn dedupe_prompts(prompts: Vec<ImportedPrompt>) -> Vec<ImportedPrompt> {
    let mut deduped = Vec::new();
    for prompt in prompts {
        let seen = deduped.iter().any(|existing: &ImportedPrompt| {
            existing.name.eq_ignore_ascii_case(&prompt.name)
                && existing.label.eq_ignore_ascii_case(&prompt.label)
                || names_look_truncated_duplicates(&existing.name, &prompt.name)
        });
        if !seen {
            deduped.push(prompt);
        }
    }
    deduped
}

/// Returns whether two prompt names differ only by a tiny recovered-prefix loss.
fn names_look_truncated_duplicates(existing: &str, candidate: &str) -> bool {
    let length_delta = existing.len().abs_diff(candidate.len());
    length_delta <= 2 && (existing.ends_with(candidate) || candidate.ends_with(existing))
}
