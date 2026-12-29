//! The first step: SQL as a list of words, values and signs, each with the comments that belong to it. All text is cut out
//! of the original, so that nothing can get lost.

use sqlparser::tokenizer::{Token, Tokenizer, Whitespace};

use super::FormatError;
use crate::sql_dialects::{Checker, SqlDialect};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    /// Not in quotes, so that it can be a keyword.
    Word,
    /// A name in quotes, a prompt or a parameter.
    Name,
    /// A number or text.
    Value,
    Comma,
    Period,
    Semicolon,
    Open,
    Close,
    /// An operator or anything else.
    Sign,
    /// Before each step of a query that is written as such: `|>`.
    Step,
    /// What separates statements on a line of its own: `GO`.
    Separator,
    /// After everything else, for the comments there. Has no text.
    End,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Piece {
    pub(super) kind: Kind,
    pub(super) text: String,
    /// A word in capitals.
    pub(super) word: String,
    pub(super) comments_before: Vec<Comment>,
    /// On the same line.
    pub(super) comments_after: Vec<Comment>,
    /// Whether something separates it from the piece before. The next step decides whether it stays so.
    pub(super) space: bool,
    pub(super) blank_lines: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Comment {
    pub(super) text: String,
    /// Whether it goes on to the end of the line.
    pub(super) is_line: bool,
    /// Whether nothing is before it on its line, and whether nothing is after it.
    pub(super) starts_line: bool,
    pub(super) ends_line: bool,
    /// Where it started on its line, in characters.
    pub(super) column: usize,
    pub(super) blank_lines: usize,
}

/// What stands between two pieces.
#[derive(Clone, Copy, Default)]
struct Gap {
    any: bool,
    newlines: usize,
}

struct Part<'a> {
    start: usize,
    text: &'a str,
    kind: PartKind,
}

enum PartKind {
    Piece(Kind),
    Comment { is_line: bool },
}

pub(super) fn read(sql: &str, dialect: &SqlDialect) -> Result<Vec<Piece>, FormatError> {
    let mut parts = join(parts(sql, dialect)?, sql, dialect);
    for part in &mut parts {
        if is_separator(sql, part, dialect) {
            part.kind = PartKind::Piece(Kind::Separator);
        }
    }
    Ok(attach(sql, &parts))
}

fn parts<'a>(sql: &'a str, dialect: &SqlDialect) -> Result<Vec<Part<'a>>, FormatError> {
    let readable = without_prompts(&dialect.checker.readable(sql));
    let tokens = Tokenizer::new(dialect.checker.dialect().as_ref(), &readable).tokenize_with_location();
    let tokens = tokens.map_err(|error| FormatError::Unreadable { message: error.message, line: error.location.line })?;
    let line_starts: Vec<usize> = std::iter::once(0).chain(readable.match_indices('\n').map(|(at, _)| at + 1)).collect();
    // The tokens come in order, so that each line has to be counted only once.
    let mut last = (1, 1, 0);
    let mut place = |line: u64, column: u64| {
        if (line, column) < (last.0, last.1) || line != last.0 {
            last = (line, 1, line_starts.get(line as usize - 1).copied().unwrap_or(readable.len()));
        }
        let more: usize = readable[last.2..].chars().take((column - last.1) as usize).map(char::len_utf8).sum();
        last = (line, column, last.2 + more);
        last.2
    };
    let mut parts = Vec::new();
    let mut end_of_last = 0;
    for token in tokens {
        let (start, end) = (place(token.span.start.line, token.span.start.column), place(token.span.end.line, token.span.end.column));
        let kind = match &token.token {
            Token::EOF | Token::Whitespace(Whitespace::Space | Whitespace::Newline | Whitespace::Tab) => continue,
            Token::Whitespace(Whitespace::SingleLineComment { .. }) => PartKind::Comment { is_line: true },
            Token::Whitespace(Whitespace::MultiLineComment(_)) => PartKind::Comment { is_line: false },
            token => PartKind::Piece(kind_of(token)),
        };
        overlooked(sql, end_of_last..start, &mut parts);
        end_of_last = end;
        let text = &sql[start..end];
        parts.push(Part { start, text: if matches!(kind, PartKind::Comment { .. }) { text.trim_end() } else { text }, kind });
    }
    overlooked(sql, end_of_last..sql.len(), &mut parts);
    Ok(parts)
}

/// What [`Checker::readable`] hides from the parser.
fn overlooked<'a>(sql: &'a str, range: std::ops::Range<usize>, parts: &mut Vec<Part<'a>>) {
    let mut at = range.start;
    while let Some(skipped) = sql[at..range.end].find(|value: char| !value.is_whitespace()) {
        let start = at + skipped;
        let left = &sql[start..range.end];
        // A comment in Informix. FileMaker's `{d '2026-01-31'}` has something between its brackets that is read.
        let (length, kind) = match left.find('}') {
            Some(end) if left.starts_with('{') => (end + 1, PartKind::Comment { is_line: false }),
            _ => {
                let length = left.find(char::is_whitespace).unwrap_or(left.len());
                let is_word = left[..length].chars().all(char::is_alphanumeric);
                (length, PartKind::Piece(if is_word { Kind::Word } else { Kind::Sign }))
            }
        };
        parts.push(Part { start, text: &left[..length], kind });
        at = start + length;
    }
}

fn kind_of(token: &Token) -> Kind {
    match token {
        Token::Word(word) if word.quote_style.is_none() => Kind::Word,
        Token::Word(_) | Token::Placeholder(_) => Kind::Name,
        Token::VerticalBarRightAngleBracket => Kind::Step,
        Token::Comma => Kind::Comma,
        Token::Period => Kind::Period,
        Token::SemiColon => Kind::Semicolon,
        Token::LParen | Token::LBracket | Token::LBrace => Kind::Open,
        Token::RParen | Token::RBracket | Token::RBrace => Kind::Close,
        Token::Number(..)
        | Token::SingleQuotedString(_)
        | Token::DoubleQuotedString(_)
        | Token::TripleSingleQuotedString(_)
        | Token::TripleDoubleQuotedString(_)
        | Token::DollarQuotedString(_)
        | Token::SingleQuotedByteStringLiteral(_)
        | Token::DoubleQuotedByteStringLiteral(_)
        | Token::TripleSingleQuotedByteStringLiteral(_)
        | Token::TripleDoubleQuotedByteStringLiteral(_)
        | Token::SingleQuotedRawStringLiteral(_)
        | Token::DoubleQuotedRawStringLiteral(_)
        | Token::TripleSingleQuotedRawStringLiteral(_)
        | Token::TripleDoubleQuotedRawStringLiteral(_)
        | Token::NationalStringLiteral(_)
        | Token::EscapedStringLiteral(_)
        | Token::UnicodeStringLiteral(_)
        | Token::HexStringLiteral(_) => Kind::Value,
        _ => Kind::Sign,
    }
}

/// `??a name??` as a word of the same length.
pub(super) fn without_prompts(sql: &str) -> String {
    let mut text = String::with_capacity(sql.len());
    let mut left = sql;
    while let Some(start) = left.find("??") {
        let after = &left[start + 2..];
        let length = after.find("??").filter(|length| *length > 0 && after[..*length].chars().all(|value| value.is_alphanumeric() || value == '_'));
        text.push_str(&left[..start]);
        match length {
            Some(length) => {
                text.push_str("__");
                text.push_str(&after[..length]);
                text.push_str("__");
                left = &after[length + 2..];
            }
            None => {
                text.push_str("??");
                left = after;
            }
        }
    }
    text + left
}

/// Joins what the parser takes for several things although a space between them would be wrong.
fn join<'a>(parts: Vec<Part<'a>>, sql: &'a str, dialect: &SqlDialect) -> Vec<Part<'a>> {
    let mut joined: Vec<Part> = Vec::with_capacity(parts.len());
    let mut end_of_last = 0;
    for (at, part) in parts.iter().enumerate() {
        if part.start < end_of_last {
            continue;
        }
        let kind = match part.kind {
            PartKind::Comment { is_line } => {
                joined.push(Part { start: part.start, text: part.text, kind: PartKind::Comment { is_line } });
                continue;
            }
            PartKind::Piece(kind) => kind,
        };
        let is_prompt = part.text.starts_with("??") && part.text.len() > 4;
        let kind = if is_prompt { Kind::Name } else { kind };
        // A place for files in Snowflake: @stage/path/file.csv
        let end_of_path = || {
            let length = sql[part.start..].find(|value: char| value.is_whitespace() || "(),;'".contains(value));
            length.map_or(sql.len(), |length| part.start + length)
        };
        let is_path = dialect.checker == Checker::Snowflake && part.text.starts_with('@') && kind == Kind::Sign;
        if let Some(end) = end_of_type(&parts[at..]).or_else(|| is_path.then(end_of_path)) {
            end_of_last = end;
            joined.push(Part { start: part.start, text: &sql[part.start..end], kind: PartKind::Piece(Kind::Name) });
            continue;
        }
        let touches = joined.last().is_some_and(|last| last.start + last.text.len() == part.start);
        let is_free = match joined.as_slice() {
            [.., before, last] => before.start + before.text.len() < last.start || matches!(before.kind, PartKind::Piece(Kind::Sign | Kind::Open | Kind::Comma)),
            _ => true,
        };
        if touches && let Some(Part { start, text, kind: PartKind::Piece(last) }) = joined.last_mut() {
            // `:name`, `@name` and `+=`.
            let is_parameter = matches!(*text, ":" | "@" | "@@" | "$") && matches!(kind, Kind::Word | Kind::Name | Kind::Value) && is_free;
            let is_assignment = part.text == "=" && matches!(*text, "+" | "-" | "*" | "/" | "%" | "&" | "|" | "^");
            if *last == Kind::Sign && (is_parameter || is_assignment) {
                *text = &sql[*start..part.start + part.text.len()];
                *last = if is_parameter { Kind::Name } else { Kind::Sign };
                continue;
            }
        }
        joined.push(Part { start: part.start, text: part.text, kind: PartKind::Piece(kind) });
    }
    joined
}

/// Where a type such as `ARRAY<STRUCT<a INT64>>` ends that `parts` start with.
fn end_of_type(parts: &[Part]) -> Option<usize> {
    let [first, open, inside, ..] = parts else { return None };
    let is_type = ["ARRAY", "STRUCT", "MAP", "TABLE", "RANGE"].iter().any(|name| first.text.eq_ignore_ascii_case(name));
    if !is_type || open.text != "<" || open.start != first.start + first.text.len() || !matches!(inside.kind, PartKind::Piece(Kind::Word | Kind::Name)) {
        return None;
    }
    let mut depth = 0;
    for part in &parts[1..] {
        match part.text {
            "<" => depth += 1,
            ">" => depth -= 1,
            ">>" => depth -= 2,
            "," | ":" | "(" | ")" => {}
            _ if matches!(part.kind, PartKind::Piece(Kind::Word | Kind::Name | Kind::Value)) => {}
            _ => return None,
        }
        if depth <= 0 {
            return (depth == 0).then_some(part.start + part.text.len());
        }
    }
    None
}

fn is_separator(sql: &str, part: &Part, dialect: &SqlDialect) -> bool {
    let is_one = match dialect.checker {
        Checker::Mssql | Checker::AdaptiveServer => part.text.eq_ignore_ascii_case("GO"),
        Checker::Oracle => part.text == "/",
        _ => false,
    };
    let is_blank = |text: &str| text.chars().all(char::is_whitespace);
    let (before, after) = (&sql[..part.start], &sql[part.start + part.text.len()..]);
    is_one && is_blank(before.rsplit('\n').next().unwrap_or_default()) && is_blank(after.split('\n').next().unwrap_or_default())
}

fn attach(sql: &str, parts: &[Part]) -> Vec<Piece> {
    let mut pieces: Vec<Piece> = Vec::new();
    let mut waiting: Vec<Comment> = Vec::new();
    let mut end_of_last = 0;
    let gap = |from: usize, to: usize| Gap { any: to > from, newlines: sql[from..to].matches('\n').count() };
    for (at, part) in parts.iter().enumerate() {
        let before = gap(end_of_last, part.start);
        end_of_last = part.start + part.text.len();
        let starts_line = at == 0 || before.newlines > 0;
        let blank_lines = if at == 0 { 0 } else { before.newlines.saturating_sub(1) };
        match part.kind {
            PartKind::Comment { is_line } => {
                let ends_line = is_line || parts.get(at + 1).is_none_or(|next| gap(end_of_last, next.start).newlines > 0);
                let line = sql[..part.start].rsplit('\n').next().unwrap_or_default();
                let comment = Comment { text: part.text.to_owned(), is_line, starts_line, ends_line, column: line.chars().count(), blank_lines };
                match pieces.last_mut() {
                    Some(last) if !starts_line && ends_line && waiting.is_empty() => last.comments_after.push(comment),
                    _ => waiting.push(comment),
                }
            }
            PartKind::Piece(kind) => pieces.push(Piece {
                kind,
                text: part.text.to_owned(),
                word: if kind == Kind::Word { part.text.to_uppercase() } else { String::new() },
                comments_before: std::mem::take(&mut waiting),
                comments_after: Vec::new(),
                space: before.any,
                blank_lines,
            }),
        }
    }
    pieces.push(Piece {
        kind: Kind::End,
        text: String::new(),
        word: String::new(),
        comments_before: waiting,
        comments_after: Vec::new(),
        space: false,
        blank_lines: 0,
    });
    pieces
}

/// The same for all SQL that differs only in what formatting can change.
pub(super) fn content(pieces: &[Piece]) -> (Vec<String>, Vec<String>) {
    let texts = pieces.iter().map(|piece| if piece.kind == Kind::Word { piece.word.clone() } else { piece.text.clone() }).collect();
    let comments = pieces.iter().flat_map(|piece| piece.comments_before.iter().chain(&piece.comments_after));
    // The signs before each line can become more when long ones are wrapped.
    let words = comments.flat_map(|comment| comment.text.split_whitespace()).filter(|word| !matches!(*word, "--" | "#" | "*" | "//"));
    (texts, words.map(str::to_owned).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sql_dialects;

    fn texts(dialect: &str, sql: &str) -> Vec<String> {
        let pieces = read(sql, sql_dialects::named(dialect)).unwrap();
        pieces.into_iter().filter(|piece| piece.kind != Kind::End).map(|piece| piece.text).collect()
    }

    #[test]
    fn what_belongs_together_is_one_piece() {
        for (dialect, sql, expected) in [
            ("PostgreSQL", "a>=??start_date?? ??x??.b", vec!["a", ">=", "??start_date??", "??x??", ".", "b"]),
            ("PostgreSQL", "'??x?? é', $$it's$$ e'a\\'b'", vec!["'??x?? é'", ",", "$$it's$$", "e'a\\'b'"]),
            ("Generic SQL", "a ?? b", vec!["a", "?", "?", "b"]),
            ("Microsoft SQL Server", "set @x+=@@version, [a  b]", vec!["set", "@x", "+=", "@@version", ",", "[a  b]"]),
            ("Oracle Database", "a=:name and q'[it's]'", vec!["a", "=", ":name", "and", "q'[it's]'"]),
            ("Google BigQuery", "cast(x as ARRAY<STRUCT<a INT64, b STRING>>)", vec!["cast", "(", "x", "as", "ARRAY<STRUCT<a INT64, b STRING>>", ")"]),
            ("Google BigQuery", "array < 5 and range<5", vec!["array", "<", "5", "and", "range", "<", "5"]),
            ("Snowflake", "from @~/a-b/c.csv (x=>1)", vec!["from", "@~/a-b/c.csv", "(", "x", "=>", "1", ")"]),
            ("Microsoft Access", "a=#1/31/2026#", vec!["a", "=", "#1/31/2026#"]),
            ("Claris FileMaker", "a={d '2026-01-31'}", vec!["a", "=", "{d", "'2026-01-31'", "}"]),
            ("IBM Db2", "a for read only;", vec!["a", "for", "read", "only", ";"]),
            ("SQLite", "é, 'ü' -- ä\n, ö", vec!["é", ",", "'ü'", ",", "ö"]),
        ] {
            assert_eq!(texts(dialect, sql), expected, "{dialect}");
        }
    }

    #[test]
    fn comments_belong_to_what_they_stand_beside() {
        let pieces = read("-- first\n\na, -- of the comma\n/* own */\n/* beside */ b /* after b */ c\n-- last", sql_dialects::named("SQLite")).unwrap();
        let of = |comments: &[Comment]| comments.iter().map(|comment| comment.text.clone()).collect::<Vec<_>>();
        let found: Vec<_> = pieces.iter().map(|piece| (piece.text.as_str(), of(&piece.comments_before), of(&piece.comments_after))).collect();
        let list = |texts: &[&str]| texts.iter().map(|text| (*text).to_owned()).collect::<Vec<_>>();
        assert_eq!(
            found,
            [
                ("a", list(&["-- first"]), vec![]),
                (",", vec![], list(&["-- of the comma"])),
                ("b", list(&["/* own */", "/* beside */"]), vec![]),
                ("c", list(&["/* after b */"]), vec![]),
                ("", list(&["-- last"]), vec![]),
            ]
        );
        assert_eq!(pieces[0].blank_lines, 1);
        // Informix writes them in braces.
        let pieces = read("select {it's one} a", sql_dialects::named("IBM Informix")).unwrap();
        assert_eq!(of(&pieces[1].comments_before), ["{it's one}"]);
    }

    #[test]
    fn a_separator_is_alone_on_its_line() {
        let kinds = |dialect: &str, sql: &str| read(sql, sql_dialects::named(dialect)).unwrap().iter().filter(|piece| piece.kind == Kind::Separator).count();
        assert_eq!(kinds("Microsoft SQL Server", "select 1\r\ngo\r\nselect go\n  GO"), 2);
        assert_eq!(kinds("Oracle Database", "select 1 / 2\n/\n"), 1);
        assert_eq!(kinds("SQLite", "select 1\ngo"), 0);
    }

    #[test]
    fn what_has_no_end_cannot_be_read() {
        let error = read("select 1,\n 'open", sql_dialects::named("SQLite")).unwrap_err();
        assert!(matches!(error, FormatError::Unreadable { line: 2, .. }), "{error:?}");
    }
}
