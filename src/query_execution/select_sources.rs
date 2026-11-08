//! Works out which underlying expression each SELECT-list item reads, so saved page-layout
//! styling can follow a column when its alias or position changes.

use crate::state::ResultColumn;

const NOT_ALIAS_WORDS: [&str; 8] = ["end", "null", "true", "false", "asc", "desc", "and", "or"];

/// Records each result column's source expression when the SELECT list can be read reliably.
pub(crate) fn annotate_result_columns(columns: &mut [ResultColumn], sql: &str) {
    let Some(sources) = select_list_sources(sql) else {
        return;
    };
    if sources.len() != columns.len() {
        return;
    }
    for (column, source) in columns.iter_mut().zip(sources) {
        column.source = source;
    }
}

/// Replaces column sources with database-reported origins (`col:table.column`).
///
/// A column selected more than once gets a `#n` suffix so every identity stays unique.
pub(crate) fn apply_origins(columns: &mut [ResultColumn], origins: &[Option<(String, String)>]) {
    if origins.len() != columns.len() {
        return;
    }
    let mut seen: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for (column, origin) in columns.iter_mut().zip(origins) {
        let Some((table, name)) = origin else { continue };
        let base = format!("col:{}.{}", table.to_lowercase(), name.to_lowercase());
        let count = seen.entry(base.clone()).or_insert(0);
        *count += 1;
        column.source = Some(if *count == 1 { base } else { format!("{base}#{count}") });
    }
}

/// Returns one normalized source per SELECT item, or `None` when the list cannot be mapped
/// (a `*`, no SELECT, or an unreadable statement).
pub(crate) fn select_list_sources(sql: &str) -> Option<Vec<Option<String>>> {
    let cleaned = strip_comments(sql);
    let items = select_items(&cleaned)?;
    if items.is_empty() || items.iter().any(|item| item.trim() == "*" || item.trim().ends_with(".*")) {
        return None;
    }
    let expressions: Vec<String> = items.iter().map(|item| source_expression(item)).collect();
    let stripped: Vec<String> = expressions.iter().map(|expr| strip_qualifier(expr)).collect();
    Some(
        expressions
            .iter()
            .zip(&stripped)
            .map(|(full, short)| {
                if full.is_empty() {
                    return None;
                }
                // Keep the qualifier only where dropping it would make two items collide.
                let duplicated = stripped.iter().filter(|other| *other == short).count() > 1;
                Some(format!("expr:{}", if duplicated { full } else { short }))
            })
            .collect(),
    )
}

/// Removes `--` and `/* */` comments, leaving string literals alone.
fn strip_comments(sql: &str) -> String {
    let chars: Vec<char> = sql.chars().collect();
    let mut output = String::new();
    let mut index = 0;
    let mut quote: Option<char> = None;
    while index < chars.len() {
        let ch = chars[index];
        if let Some(q) = quote {
            output.push(ch);
            if ch == q {
                quote = None;
            }
        } else if ch == '\'' || ch == '"' || ch == '`' {
            quote = Some(ch);
            output.push(ch);
        } else if ch == '-' && chars.get(index + 1) == Some(&'-') {
            while index < chars.len() && chars[index] != '\n' {
                index += 1;
            }
            continue;
        } else if ch == '/' && chars.get(index + 1) == Some(&'*') {
            index += 2;
            while index + 1 < chars.len() && !(chars[index] == '*' && chars[index + 1] == '/') {
                index += 1;
            }
            index += 2;
            output.push(' ');
            continue;
        } else {
            output.push(ch);
        }
        index += 1;
    }
    output
}

/// Splits the main SELECT list into its comma-separated items.
fn select_items(sql: &str) -> Option<Vec<String>> {
    let chars: Vec<char> = sql.chars().collect();
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    let mut start: Option<usize> = None;
    let mut index = 0;
    // Find the first top-level SELECT.
    while index < chars.len() {
        let ch = chars[index];
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            }
        } else if matches!(ch, '\'' | '"' | '`') {
            quote = Some(ch);
        } else if ch == '(' {
            depth += 1;
        } else if ch == ')' {
            depth -= 1;
        } else if depth == 0 && keyword_at(&chars, index, "select") {
            start = Some(index + "select".len());
            break;
        }
        index += 1;
    }
    let mut index = start?;
    let mut items = Vec::new();
    let mut current = String::new();
    depth = 0;
    quote = None;
    while index < chars.len() {
        let ch = chars[index];
        if let Some(q) = quote {
            current.push(ch);
            if ch == q {
                quote = None;
            }
        } else if matches!(ch, '\'' | '"' | '`') {
            quote = Some(ch);
            current.push(ch);
        } else if ch == '[' {
            quote = Some(']');
            current.push(ch);
        } else if ch == '(' {
            depth += 1;
            current.push(ch);
        } else if ch == ')' {
            depth -= 1;
            current.push(ch);
        } else if depth == 0 && ch == ',' {
            items.push(std::mem::take(&mut current));
        } else if depth == 0
            && (keyword_at(&chars, index, "from")
                || keyword_at(&chars, index, "union")
                || ch == ';')
        {
            break;
        } else {
            current.push(ch);
        }
        index += 1;
    }
    items.push(current);
    let first = items.first_mut()?;
    // Drop DISTINCT / ALL after SELECT.
    let trimmed = first.trim_start();
    for word in ["distinct", "all"] {
        if trimmed.len() > word.len()
            && trimmed[..word.len()].eq_ignore_ascii_case(word)
            && trimmed[word.len()..].starts_with(char::is_whitespace)
        {
            *first = trimmed[word.len()..].to_string();
            break;
        }
    }
    Some(items.into_iter().map(|item| item.trim().to_string()).collect())
}

/// Returns true when `word` appears at `index` as a whole word, ignoring case.
fn keyword_at(chars: &[char], index: usize, word: &str) -> bool {
    let len = word.chars().count();
    if index + len > chars.len() {
        return false;
    }
    let candidate: String = chars[index..index + len].iter().collect();
    if !candidate.eq_ignore_ascii_case(word) {
        return false;
    }
    let before_ok = index == 0 || !is_identifier_char(chars[index - 1]);
    let after_ok = chars.get(index + len).is_none_or(|ch| !is_identifier_char(*ch));
    before_ok && after_ok
}

/// Returns true for characters that can be part of an unquoted identifier.
fn is_identifier_char(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_' || ch == '$'
}

/// Removes a trailing alias and normalizes the remaining expression.
fn source_expression(item: &str) -> String {
    let lower = item.trim();
    let (expression, _) = split_alias(lower);
    normalize_expression(expression)
}

/// Splits `expr AS alias` / `expr alias` into the expression and alias text.
fn split_alias(item: &str) -> (&str, Option<&str>) {
    let bytes: Vec<char> = item.chars().collect();
    // Scan for the last top-level whitespace-delimited token.
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    let mut last_split: Option<usize> = None;
    for (index, ch) in item.char_indices() {
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            }
            continue;
        }
        match ch {
            '\'' | '"' | '`' => quote = Some(ch),
            '[' => quote = Some(']'),
            '(' => depth += 1,
            ')' => depth -= 1,
            c if c.is_whitespace() && depth == 0 => last_split = Some(index),
            _ => {}
        }
    }
    let _ = bytes;
    let Some(split) = last_split else {
        return (item, None);
    };
    let (head, tail) = item.split_at(split);
    let alias = tail.trim();
    let head_trimmed = head.trim_end();
    let alias_word = alias.trim_matches(|c| matches!(c, '"' | '`' | '[' | ']'));
    let is_ident = !alias_word.is_empty()
        && alias_word.chars().all(is_identifier_char)
        && !alias_word.chars().next().is_some_and(|c| c.is_ascii_digit());
    if !is_ident || NOT_ALIAS_WORDS.contains(&alias_word.to_ascii_lowercase().as_str()) {
        return (item, None);
    }
    // `expr AS alias`
    let head_lower = head_trimmed.to_ascii_lowercase();
    if let Some(without_as) = head_lower.strip_suffix(" as") {
        return (&head_trimmed[..without_as.len()], Some(alias));
    }
    // `expr alias`: the head must end like a complete expression, not an operator.
    let ends_with_operator = head_trimmed
        .chars()
        .last()
        .is_none_or(|c| "+-*/|=<>,.(%&^".contains(c));
    let ends_with_keyword = head_lower
        .rsplit(char::is_whitespace)
        .next()
        .is_some_and(|word| ["and", "or", "not", "is", "like", "in", "when", "then", "else", "case"].contains(&word));
    if ends_with_operator || ends_with_keyword {
        (item, None)
    } else {
        (head_trimmed, Some(alias))
    }
}

/// Lowercases, removes whitespace and identifier quoting.
fn normalize_expression(expression: &str) -> String {
    let mut output = String::new();
    let mut quote: Option<char> = None;
    for ch in expression.chars() {
        match quote {
            Some(q) => {
                if ch == q {
                    quote = None;
                } else {
                    output.extend(ch.to_lowercase());
                }
            }
            None => match ch {
                '"' | '`' => quote = Some(ch),
                '[' => quote = Some(']'),
                c if c.is_whitespace() => {}
                c => output.extend(c.to_lowercase()),
            },
        }
    }
    output
}

/// Drops the table qualifier from a simple `table.column` reference.
fn strip_qualifier(expression: &str) -> String {
    let simple = expression.chars().all(|c| is_identifier_char(c) || c == '.');
    if simple && let Some((_, column)) = expression.rsplit_once('.') {
        return column.to_string();
    }
    expression.to_string()
}

#[cfg(test)]
mod tests {
    use super::select_list_sources;

    fn sources(sql: &str) -> Vec<String> {
        select_list_sources(sql)
            .expect("mappable")
            .into_iter()
            .map(|source| source.unwrap_or_default())
            .collect()
    }

    #[test]
    fn aliases_and_qualifiers_do_not_change_the_source() {
        assert_eq!(
            sources("SELECT s.unit_price AS price, quantity qty, UPPER(name) AS n FROM sales s"),
            ["expr:unit_price", "expr:quantity", "expr:upper(name)"]
        );
        assert_eq!(
            sources("select unit_price, quantity from sales"),
            ["expr:unit_price", "expr:quantity"]
        );
    }

    #[test]
    fn reordering_yields_the_same_sources() {
        let mut first = sources("SELECT a, b AS x, c FROM t");
        let second = sources("SELECT c, a, b FROM t");
        first.sort();
        let mut second_sorted = second.clone();
        second_sorted.sort();
        assert_eq!(first, second_sorted);
    }

    #[test]
    fn commas_inside_functions_and_strings_do_not_split() {
        assert_eq!(
            sources("SELECT COALESCE(a, b) AS c, 'x,y' AS d, CASE WHEN a > 1 THEN 1 ELSE 0 END AS e FROM t"),
            ["expr:coalesce(a,b)", "expr:'x,y'", "expr:casewhena>1then1else0end"]
        );
    }

    #[test]
    fn colliding_columns_keep_their_qualifier() {
        assert_eq!(
            sources("SELECT a.id, b.id FROM a JOIN b ON a.k = b.k"),
            ["expr:a.id", "expr:b.id"]
        );
    }

    #[test]
    fn database_origins_override_parsed_sources_and_stay_unique() {
        use super::apply_origins;
        use crate::state::ResultColumn;
        let mut columns = vec![
            ResultColumn { name: "id".into(), source: Some("expr:id".into()) },
            ResultColumn { name: "id2".into(), source: None },
            ResultColumn { name: "total".into(), source: Some("expr:sum(x)".into()) },
        ];
        let origins = vec![
            Some(("Sales".to_string(), "ID".to_string())),
            Some(("sales".to_string(), "id".to_string())),
            None,
        ];
        apply_origins(&mut columns, &origins);
        assert_eq!(columns[0].source.as_deref(), Some("col:sales.id"));
        assert_eq!(columns[1].source.as_deref(), Some("col:sales.id#2"));
        assert_eq!(columns[2].source.as_deref(), Some("expr:sum(x)"));
    }

    #[test]
    fn star_or_missing_select_cannot_be_mapped() {
        assert!(select_list_sources("SELECT * FROM t").is_none());
        assert!(select_list_sources("SELECT t.*, a FROM t").is_none());
        assert!(select_list_sources("PRAGMA table_info(t)").is_none());
    }

    #[test]
    fn comments_distinct_and_ctes_are_handled() {
        assert_eq!(
            sources("WITH x AS (SELECT 1 AS one) -- note\nSELECT DISTINCT /* c */ a, b FROM x"),
            ["expr:a", "expr:b"]
        );
    }
}
