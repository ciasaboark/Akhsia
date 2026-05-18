//! Cognos IMR SQL extraction and normalization.

use regex::Regex;

use crate::import::imr::common::{
    TITLE_STOP_WORDS, contains_sql_signal, dedupe_preserving_order, find_bytes,
    looks_like_sql_start, looks_like_structural_record,
};

/// Extracts raw SQL blocks from printable Contents text.
pub(super) fn find_sql_blocks(contents_text: &str) -> Vec<String> {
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
pub(super) fn locate_sql_regions(sql_blocks: &[String], contents_bytes: &[u8]) -> Vec<Vec<u8>> {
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

/// Rebuilds SQL regions while replacing binary prompt markers with prompt tokens.
pub(super) fn normalize_sql_blocks(
    prompts: &[crate::import::ImportedPrompt],
    sql_regions: &[Vec<u8>],
) -> Vec<String> {
    sql_regions
        .iter()
        .map(|region| rebuild_sql_region(region, prompts))
        .filter(|sql| contains_sql_signal(sql))
        .collect()
}

/// Decodes one SQL byte region and inserts generic prompt markers.
fn rebuild_sql_region(region: &[u8], prompts: &[crate::import::ImportedPrompt]) -> String {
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
            let marker = format!(
                "%prompt_{:02x}_{:02x}%",
                region[index + 2],
                region[index + 4]
            );
            if let Some(prompt) = prompts
                .iter()
                .find(|prompt| prompt.sql_token.as_deref() == Some(marker.as_str()))
            {
                output.push_str("??");
                output.push_str(&prompt.name);
                output.push_str("??");
            } else {
                output.push_str(&marker);
            }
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
