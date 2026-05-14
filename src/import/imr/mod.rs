//! Cognos IMR import parser.

use std::fs::File;
use std::io::Read;
use std::path::Path;

use regex::Regex;

use super::{
    ImportContext, ImportSourceKind, ImportWarning, ImportedPrompt, ImportedReportDraft,
    format_import_sql, imported_description, placeholder_sql_for_missing_query,
};

const STREAMS_TO_SCAN: [&str; 4] = ["Contents", "ReportHeader", "SnapshotData", "SnapshotHeader"];
const TITLE_STOP_WORDS: [&str; 8] = [
    "Times New Roman",
    "Arial",
    "General",
    "Text Frame",
    "Page Header",
    "Page Footer",
    "Report Body",
    "Column titles",
];

/// Stores the extracted stream text and bytes needed by the IMR parser.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ImrStreams {
    /// Printable strings extracted from the Contents stream.
    pub(crate) contents_text: String,
    /// Raw bytes extracted from the Contents stream.
    pub(crate) contents_bytes: Vec<u8>,
    /// Printable strings extracted from the ReportHeader stream.
    pub(crate) report_header_text: String,
    /// Printable strings extracted from the SnapshotData stream.
    pub(crate) snapshot_text: String,
}

/// Stores structured fields extracted from an IMR report.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ImrDocument {
    /// Best report title found in the contents stream.
    pub(crate) title: Option<String>,
    /// Catalog path extracted from the report header.
    pub(crate) catalog_path: Option<String>,
    /// Original report path extracted from the report header.
    pub(crate) original_report_path: Option<String>,
    /// Raw SQL blocks found from printable stream text.
    pub(crate) sql_blocks: Vec<String>,
    /// SQL blocks rebuilt from bytes with prompt placeholders.
    pub(crate) normalized_sql_blocks: Vec<String>,
    /// Catalog entries used when no SQL is embedded.
    pub(crate) catalog_entries: Vec<String>,
    /// Prompt definitions extracted from the report.
    pub(crate) prompts: Vec<ImportedPrompt>,
}

/// Imports one IMR file from disk.
pub(crate) fn import_imr_from_path(
    path: &Path,
    context: &ImportContext,
) -> Result<ImportedReportDraft, String> {
    let streams = read_imr_streams(path)?;
    Ok(import_imr_streams(&streams, context))
}

/// Imports already-extracted IMR streams into an Akhsia report draft.
pub(crate) fn import_imr_streams(
    streams: &ImrStreams,
    context: &ImportContext,
) -> ImportedReportDraft {
    let document = parse_imr_streams(streams);
    let mut warnings = Vec::new();

    if !document.catalog_entries.is_empty() {
        warnings.push(ImportWarning::CatalogEntriesDetected);
    }
    if !document.prompts.is_empty() {
        warnings.push(ImportWarning::PromptsDetected);
    }

    let sql_body = document
        .normalized_sql_blocks
        .first()
        .or_else(|| document.sql_blocks.first())
        .map(String::as_str)
        .filter(|sql| contains_sql_signal(sql))
        .map(str::to_string);

    let sql_body = match sql_body {
        Some(sql) => sql,
        None => {
            warnings.insert(0, ImportWarning::NoUsableSql);
            placeholder_sql_for_missing_query(context)
        }
    };

    let sql = format_import_sql(
        context,
        ImportSourceKind::Imr,
        &warnings,
        &document.catalog_entries,
        &document.prompts,
        &sql_body,
    );

    ImportedReportDraft {
        title: document.title,
        description: imported_description(context),
        sql,
        source_kind: ImportSourceKind::Imr,
        warnings,
        catalog_entries: document.catalog_entries,
        prompts: document.prompts,
    }
}

/// Parses text and bytes extracted from the supported IMR streams.
pub(crate) fn parse_imr_streams(streams: &ImrStreams) -> ImrDocument {
    let mut document = ImrDocument {
        title: find_report_title(&streams.contents_text),
        ..ImrDocument::default()
    };
    parse_report_header(&mut document, &streams.report_header_text);
    document.sql_blocks = find_sql_blocks(&streams.contents_text);
    let sql_regions = locate_sql_regions(&document.sql_blocks, &streams.contents_bytes);
    document.prompts = find_prompts(&streams.contents_text, &streams.contents_bytes);
    assign_prompt_slots(&mut document.prompts, &sql_regions);
    document.normalized_sql_blocks = normalize_sql_blocks(&document.prompts, &sql_regions);
    document.catalog_entries = if document.sql_blocks.is_empty() {
        find_catalog_entries(&streams.contents_text)
    } else {
        Vec::new()
    };
    document
}

/// Reads the supported OLE streams from an IMR compound document.
fn read_imr_streams(path: &Path) -> Result<ImrStreams, String> {
    let mut compound = cfb::open(path)
        .map_err(|error| format!("Unable to open IMR file {}: {error}", path.display()))?;

    let contents_bytes = read_stream_bytes(&mut compound, "Contents").unwrap_or_default();
    let contents_text = printable_strings(&contents_bytes, 3).join("\n");
    let report_header_text = read_stream_bytes(&mut compound, "ReportHeader")
        .map(|bytes| printable_strings(&bytes, 3).join("\n"))
        .unwrap_or_default();
    let snapshot_text = read_stream_bytes(&mut compound, "SnapshotData")
        .map(|bytes| printable_strings(&bytes, 3).join("\n"))
        .unwrap_or_default();

    /*
     * Touch all known streams so future parser work can add fields without
     * changing the OLE access path. Missing streams are normal in older files.
     */
    for stream_name in STREAMS_TO_SCAN {
        let _ = compound.open_stream(stream_name);
    }

    Ok(ImrStreams {
        contents_text,
        contents_bytes,
        report_header_text,
        snapshot_text,
    })
}

/// Reads one named stream from an open IMR compound file.
fn read_stream_bytes(
    compound: &mut cfb::CompoundFile<File>,
    stream_name: &str,
) -> Result<Vec<u8>, String> {
    let mut stream = compound
        .open_stream(stream_name)
        .map_err(|error| format!("Unable to open IMR stream {stream_name}: {error}"))?;
    let mut bytes = Vec::new();
    stream
        .read_to_end(&mut bytes)
        .map_err(|error| format!("Unable to read IMR stream {stream_name}: {error}"))?;
    Ok(bytes)
}

/// Returns printable string runs from binary stream bytes.
fn printable_strings(bytes: &[u8], min_len: usize) -> Vec<String> {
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

/// Extracts the catalog and original report path from ReportHeader text.
fn parse_report_header(document: &mut ImrDocument, header_text: &str) {
    for line in header_text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
    {
        let lowered = line.to_ascii_lowercase();
        if lowered.ends_with(".cat") {
            document.catalog_path = Some(line.to_string());
        } else if lowered.ends_with(".imrg") {
            document.original_report_path = Some(line.to_string());
        }
    }
}

/// Finds the best report title from the printable Contents text.
fn find_report_title(contents_text: &str) -> Option<String> {
    let lines: Vec<_> = contents_text.lines().map(str::trim).collect();
    for (index, line) in lines.iter().enumerate() {
        if *line != "Title" {
            continue;
        }
        for candidate in lines.iter().skip(index + 1).take(5) {
            if !candidate.is_empty()
                && !TITLE_STOP_WORDS.contains(candidate)
                && !candidate.starts_with("At")
            {
                return Some(candidate.trim_start_matches('&').trim().to_string());
            }
        }
    }
    None
}

/// Extracts raw SQL blocks from printable Contents text.
fn find_sql_blocks(contents_text: &str) -> Vec<String> {
    let lines: Vec<_> = contents_text.lines().map(str::trim_end).collect();
    let mut blocks = Vec::new();
    let mut index = 0;
    while index < lines.len() {
        let line = lines[index].trim();
        if !looks_like_sql_start(line) {
            index += 1;
            continue;
        }

        let mut block_lines = vec![line.to_string()];
        index += 1;
        while index < lines.len() {
            let candidate = lines[index].trim_end();
            let stripped = candidate.trim();
            if stripped.is_empty()
                || stripped.starts_with("At")
                    && stripped.chars().nth(2).is_some_and(char::is_uppercase)
                || TITLE_STOP_WORDS.contains(&stripped)
                || looks_like_structural_record(stripped)
            {
                break;
            }
            block_lines.push(candidate.to_string());
            index += 1;
        }

        let sql_text = block_lines.join("\n").trim().to_string();
        if contains_sql_signal(&sql_text) {
            blocks.push(sql_text);
        }
    }

    dedupe_preserving_order(blocks)
}

/// Locates raw byte regions matching extracted SQL blocks.
fn locate_sql_regions(sql_blocks: &[String], contents_bytes: &[u8]) -> Vec<Vec<u8>> {
    if sql_blocks.is_empty() {
        return Vec::new();
    }

    let mut starts = Vec::new();
    let mut search_from = 0;
    for block in sql_blocks {
        let first_line = block
            .lines()
            .find(|line| !line.trim().is_empty())
            .unwrap_or_default();
        let anchor = first_line.as_bytes();
        if anchor.is_empty() {
            continue;
        }
        if let Some(offset) = find_bytes(&contents_bytes[search_from..], anchor) {
            let start = search_from + offset;
            starts.push(start);
            search_from = start + anchor.len();
        }
    }

    let mut regions = Vec::new();
    for (index, start) in starts.iter().copied().enumerate() {
        let next_start = starts.get(index + 1).copied();
        let form_start =
            find_bytes(&contents_bytes[start..], b"AtFormObj").map(|offset| start + offset);
        let end = [next_start, form_start]
            .into_iter()
            .flatten()
            .filter(|candidate| *candidate > start)
            .min()
            .unwrap_or(contents_bytes.len());
        regions.push(contents_bytes[start..end].to_vec());
    }
    regions
}

/// Finds one byte slice inside another.
fn find_bytes(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

/// Extracts catalog-entry paths from printable Contents text.
fn find_catalog_entries(contents_text: &str) -> Vec<String> {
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

/// Extracts prompt definitions from text and bytes.
fn find_prompts(contents_text: &str, contents_bytes: &[u8]) -> Vec<ImportedPrompt> {
    let prompts = parse_type_in_prompt_sections(contents_bytes);
    if !prompts.is_empty() {
        return dedupe_prompts(prompts);
    }
    dedupe_prompts(find_prompts_from_text(contents_text))
}

/// Extracts prompt definitions directly from AtTypeInPrompt byte sections.
fn parse_type_in_prompt_sections(contents_bytes: &[u8]) -> Vec<ImportedPrompt> {
    let mut prompts = Vec::new();
    let marker = b"AtTypeInPrompt";
    let mut search_from = 0;
    while let Some(offset) = find_bytes(&contents_bytes[search_from..], marker) {
        let marker_index = search_from + offset;
        let mut position = marker_index + marker.len();
        for _ in 0..32 {
            let Some((prompt, next_position)) =
                parse_length_prefixed_prompt_at(contents_bytes, position)
            else {
                break;
            };
            prompts.push(prompt);
            position = next_position;
        }
        search_from = marker_index + marker.len();
    }
    prompts
}

/// Parses one length-prefixed prompt record.
fn parse_length_prefixed_prompt_at(
    contents_bytes: &[u8],
    position: usize,
) -> Option<(ImportedPrompt, usize)> {
    let (name, cursor) = read_length_prefixed_ascii(contents_bytes, position)?;
    let (label, cursor) = read_length_prefixed_ascii(contents_bytes, cursor)?;
    let boundary = find_prompt_record_boundary(contents_bytes, cursor)?;
    let value = extract_prompt_value_from_record(
        &contents_bytes[cursor..boundary.record_end],
        &name,
        &label,
    );
    let prompt_type = infer_prompt_type(&name, &label, value.as_deref());
    Some((
        ImportedPrompt {
            name,
            label,
            value,
            prompt_type,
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
fn find_prompt_record_boundary(contents_bytes: &[u8], position: usize) -> Option<PromptBoundary> {
    let window_end = contents_bytes.len().min(position + 256);
    let window = &contents_bytes[position..window_end];
    for match_index in 0..window.len().saturating_sub(2) {
        if window[match_index + 1] != 0x80 || window[match_index + 2] == 0x80 {
            continue;
        }
        let next_position = position + match_index + 3;
        if looks_like_length_prefixed_prompt_start(contents_bytes, next_position)
            || looks_like_binary_record_start(contents_bytes, next_position)
        {
            return Some(PromptBoundary {
                record_end: position + match_index,
                next_position,
            });
        }
    }
    None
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

/// Returns whether a non-prompt binary record appears at this byte position.
fn looks_like_binary_record_start(contents_bytes: &[u8], position: usize) -> bool {
    let prefix_end = contents_bytes.len().min(position + 24);
    let prefix = &contents_bytes[position..prefix_end];
    prefix.starts_with(b"At")
        || prefix.starts_with(b"\xff\xff\x00\x00")
        || prefix[..prefix.len().min(8)]
            .windows(2)
            .any(|window| window == b"At")
}

/// Reads one Pascal-style ASCII string from bytes.
fn read_length_prefixed_ascii(contents_bytes: &[u8], position: usize) -> Option<(String, usize)> {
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

/// Fallback prompt extraction from printable text.
fn find_prompts_from_text(contents_text: &str) -> Vec<ImportedPrompt> {
    let lines: Vec<_> = contents_text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    let Some(mut index) = lines
        .iter()
        .position(|line| *line == "AtTypeInPrompt")
        .map(|value| value + 1)
    else {
        return Vec::new();
    };

    let mut prompts = Vec::new();
    while index + 1 < lines.len() {
        if looks_like_prompt_terminator(lines[index]) {
            break;
        }
        let name = lines[index];
        let label = lines[index + 1];
        if !looks_like_prompt_name(name) || !looks_like_prompt_label(label) {
            index += 1;
            continue;
        }
        let value = lines
            .get(index + 2)
            .copied()
            .filter(|value| looks_like_prompt_value(value))
            .map(strip_prompt_noise);
        let prompt_type = infer_prompt_type(name, label, value.as_deref());
        prompts.push(ImportedPrompt {
            name: strip_prompt_noise(name),
            label: strip_prompt_noise(label),
            value,
            prompt_type,
        });
        index += 3;
    }
    prompts
}

/// Correlates prompt definitions with placeholder slots found in SQL regions.
fn assign_prompt_slots(_prompts: &mut [ImportedPrompt], _sql_regions: &[Vec<u8>]) {
    /*
     * The Python prototype used prompt slot assignment to replace binary SQL
     * markers with prompt names. The first Akhsia importer surfaces prompt
     * definitions as comments and leaves unknown SQL markers as generic tokens,
     * which avoids assigning the wrong prompt to a placeholder.
     */
}

/// Rebuilds SQL regions while replacing binary prompt markers with generic tokens.
fn normalize_sql_blocks(_prompts: &[ImportedPrompt], sql_regions: &[Vec<u8>]) -> Vec<String> {
    sql_regions
        .iter()
        .map(|region| rebuild_sql_region(region))
        .filter(|sql| contains_sql_signal(sql))
        .collect()
}

/// Decodes one SQL byte region and inserts generic prompt markers.
fn rebuild_sql_region(region: &[u8]) -> String {
    let mut output = String::new();
    let mut index = 0;
    let whitespace_bytes = [0x09, 0x0A, 0x0D, 0x20];
    while index < region.len() {
        if index + 5 < region.len()
            && region[index] == 0x29
            && region[index + 1] == 0x00
            && region[index + 3] == 0x80
            && region[index + 5] == 0x00
        {
            output.push_str(&format!(
                "%prompt_{:02x}_{:02x}%",
                region[index + 2],
                region[index + 4]
            ));
            index += 6;
            while index < region.len() && !whitespace_bytes.contains(&region[index]) {
                index += 1;
            }
            continue;
        }

        match region[index] {
            b'\r' => {}
            b'\n' => output.push('\n'),
            b'\t' => output.push('\t'),
            byte if byte.is_ascii_graphic() || byte == b' ' => output.push(char::from(byte)),
            _ => {}
        }
        index += 1;
    }

    Regex::new(r"\n{3,}")
        .expect("newline regex should compile")
        .replace_all(output.trim(), "\n\n")
        .to_string()
}

/// Returns whether a line starts a SQL block.
fn looks_like_sql_start(line: &str) -> bool {
    let lowered = line.to_ascii_lowercase();
    lowered.starts_with("select") || lowered.starts_with("with ")
}

/// Returns whether text has the minimum shape of a select query.
fn contains_sql_signal(text: &str) -> bool {
    let lowered = text.to_ascii_lowercase();
    lowered.contains("select") && lowered.contains("from")
}

/// Returns whether a printable line looks like an Impromptu structure marker.
fn looks_like_structural_record(line: &str) -> bool {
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

/// Returns whether one string looks like a prompt name.
fn looks_like_prompt_name(value: &str) -> bool {
    !value.starts_with("At") && value.len() <= 40 && value.chars().any(char::is_alphabetic)
}

/// Returns whether one string looks like a prompt label.
fn looks_like_prompt_label(value: &str) -> bool {
    !value.starts_with("At")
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
        r"^[0-9]{4}-[0-9]{2}-[0-9]{2}(?: [0-9]{2}:[0-9]{2}:[0-9]{2})?[A-Za-z]?$|^[0-9]+[A-Za-z]?$",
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

/// Trims binary record punctuation from prompt strings.
fn strip_prompt_noise(value: &str) -> String {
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

/// Infers a prompt type from name, label, and optional value.
fn infer_prompt_type(name: &str, label: &str, value: Option<&str>) -> String {
    let combined = format!("{name} {label}").to_ascii_lowercase();
    if value.is_some_and(|value| {
        Regex::new(r"^[0-9]{4}-[0-9]{2}-[0-9]{2} [0-9]{2}:[0-9]{2}:[0-9]{2}$")
            .expect("datetime regex should compile")
            .is_match(value)
    }) || combined.contains("date/time")
    {
        String::from("datetime")
    } else if value.is_some_and(|value| {
        Regex::new(r"^[0-9]{4}-[0-9]{2}-[0-9]{2}[A-Za-z]?$")
            .expect("date regex should compile")
            .is_match(value)
    }) || combined.contains("date")
    {
        String::from("date")
    } else if combined.contains("number")
        || combined.contains("id")
        || combined.contains("ticket")
        || combined.contains("assignment")
        || combined.contains("warehouse")
        || combined.contains("whse")
        || value.is_some_and(|value| value.chars().all(|character| character.is_ascii_digit()))
    {
        String::from("number")
    } else if value.is_some() {
        String::from("string")
    } else {
        String::from("unknown")
    }
}

/// Deduplicates prompts while preserving first occurrence.
fn dedupe_prompts(prompts: Vec<ImportedPrompt>) -> Vec<ImportedPrompt> {
    let mut deduped = Vec::new();
    for prompt in prompts {
        let seen = deduped.iter().any(|existing: &ImportedPrompt| {
            existing.name.eq_ignore_ascii_case(&prompt.name)
                && existing.label.eq_ignore_ascii_case(&prompt.label)
        });
        if !seen {
            deduped.push(prompt);
        }
    }
    deduped
}

/// Deduplicates strings while preserving first occurrence.
fn dedupe_preserving_order(values: Vec<String>) -> Vec<String> {
    let mut output = Vec::new();
    for value in values {
        if !output.contains(&value) {
            output.push(value);
        }
    }
    output
}

#[cfg(test)]
mod tests {
    use super::{ImportContext, ImportWarning, ImrStreams, import_imr_streams, parse_imr_streams};

    /// Builds stable import context for parser tests.
    fn test_context() -> ImportContext {
        ImportContext {
            file_name: String::from("Sample.imr"),
            imported_at: String::from("2026-05-14 4:25 PM"),
        }
    }

    #[test]
    fn imports_imr_with_embedded_sql() {
        /*
         * IMR reports can store readable SQL directly in the Contents stream.
         * The import should preserve that SQL and add the standard header.
         */
        let streams = ImrStreams {
            contents_text: String::from("Title\nInventory Report\nselect id\nfrom users\n"),
            contents_bytes: b"Title\0Inventory Report\0select id\nfrom users\nAtFormObj".to_vec(),
            ..ImrStreams::default()
        };
        let draft = import_imr_streams(&streams, &test_context());

        assert_eq!(draft.title.as_deref(), Some("Inventory Report"));
        assert!(draft.sql.contains("-- Source type: Cognos Impromptu IMR"));
        assert!(draft.sql.contains("select id\nfrom users"));
        assert!(draft.warnings.is_empty());
    }

    #[test]
    fn imports_imr_catalog_entries_when_sql_is_missing() {
        /*
         * Catalog-backed reports may not expose SQL at all. The importer should
         * still create a useful placeholder report with catalog paths in
         * comments so the user can rebuild the query manually.
         */
        let streams = ImrStreams {
            contents_text: String::from("\\INTERNAL USE ONLY\\Inventory\\Iprod\\Prod Id\n"),
            ..ImrStreams::default()
        };
        let draft = import_imr_streams(&streams, &test_context());

        assert!(draft.warnings.contains(&ImportWarning::NoUsableSql));
        assert!(
            draft
                .warnings
                .contains(&ImportWarning::CatalogEntriesDetected)
        );
        assert!(
            draft
                .sql
                .contains("-- - \\INTERNAL USE ONLY\\Inventory\\Iprod\\Prod Id")
        );
        assert!(
            draft
                .sql
                .contains("select 'Unable to import SQL from Sample.imr' as warning_text")
        );
    }

    #[test]
    fn parses_imr_prompt_text_for_comments() {
        /*
         * Prompt support is not implemented in Akhsia yet, but imports should
         * expose prompt metadata as comments so the user knows what must be
         * manually replaced in the SQL.
         */
        let streams = ImrStreams {
            contents_text: String::from(
                "AtTypeInPrompt\nWHSE_ID\nEnter warehouse ID\n5\nselect id\nfrom users\n",
            ),
            contents_bytes: b"select id\nfrom users\nAtFormObj".to_vec(),
            ..ImrStreams::default()
        };
        let document = parse_imr_streams(&streams);

        assert_eq!(document.prompts.len(), 1);
        assert_eq!(document.prompts[0].name, "WHSE_ID");
        assert_eq!(document.prompts[0].value.as_deref(), Some("5"));
    }
}
