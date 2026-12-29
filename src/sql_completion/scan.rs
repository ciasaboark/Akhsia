//! Reads SQL that is still being written: its words, where the cursor is in it, and the tables that it reads from.

use std::ops::Range;

use crate::sql_dialects::Spot;

/// What the text of a dialect looks like.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Writing {
    /// Whether double quotes enclose a text, and not a name.
    pub(super) double_quotes_are_text: bool,
    pub(super) hash_comments: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// A name or a keyword, written as it is.
    Word,
    /// A name in quotes.
    Quoted,
    /// The place where the schema that is chosen for the report goes.
    SelectedSchema,
    Dot,
    Comma,
    Open,
    Close,
    /// The end of a statement.
    End,
    /// A text, a number or a prompt.
    Value,
    Other,
}

#[derive(Clone, Debug)]
struct Token {
    kind: Kind,
    /// The name without quotes. Empty for what is no name.
    text: String,
    at: Range<usize>,
}

impl Token {
    fn is(&self, words: &[&str]) -> bool {
        self.kind == Kind::Word && words.iter().any(|word| self.text.eq_ignore_ascii_case(word))
    }

    fn is_name(&self) -> bool {
        matches!(self.kind, Kind::Word | Kind::Quoted | Kind::SelectedSchema)
    }
}

/// One part of a name with dots.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Part {
    /// A name, and whether it is in quotes.
    Name(String, bool),
    SelectedSchema,
}

/// Something that a query reads from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Source {
    /// The table with what stands before it, or nothing for a subquery or a function.
    pub(super) name: Vec<Part>,
    pub(super) alias: Option<String>,
}

impl Source {
    /// What its columns can be written with.
    pub(super) fn qualifier(&self) -> Option<&str> {
        self.alias.as_deref().or(match self.name.last() {
            Some(Part::Name(name, _)) => Some(name),
            _ => None,
        })
    }
}

/// What can be written at the cursor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Place {
    Table,
    /// A new name for a table, or what follows a table.
    Alias,
    Expression,
    /// Inside a text or a comment.
    Text,
}

/// The part of a query that the cursor is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Clause {
    /// Before the first word of a query.
    Start,
    Select,
    From,
    On,
    Where,
    Group,
    Having,
    Order,
    Limit,
    /// The condition of a CASE.
    When,
    /// Between the brackets of OVER.
    Window,
    Other,
}

/// What stands before the cursor, without the name at it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Position {
    pub(super) clause: Clause,
    /// Whether there are brackets around it that are not those of a query.
    is_nested: bool,
    /// Whether a value, a name or closing brackets come right before it, so that no other value can.
    pub(super) after_value: bool,
}

impl Position {
    /// Whether a combination of keywords for `spot` can be written here.
    pub(super) fn allows(self, spot: Spot) -> bool {
        use Clause::*;
        let after = |clauses: &[Clause]| self.after_value && !self.is_nested && clauses.contains(&self.clause);
        let is_condition = matches!(self.clause, On | Where | Having | When);
        match spot {
            Spot::Query => self.clause == Start && !self.after_value,
            Spot::Join => after(&[From, On]),
            Spot::Group => after(&[From, On, Where]),
            Spot::Union => after(&[From, On, Where, Group, Having]),
            Spot::Order => after(&[From, On, Where, Group, Having]) || self.clause == Window,
            Spot::Limit => after(&[From, On, Where, Group, Having, Order]),
            Spot::Test => is_condition && self.after_value,
            Spot::Condition => is_condition && !self.after_value,
            Spot::Window => self.clause == Window && !self.after_value,
        }
    }
}

/// The function whose brackets the cursor is in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Call {
    pub(super) name: String,
    /// Where the name starts, in bytes.
    pub(super) at: usize,
    /// The commas and words between its arguments up to the cursor. The words are in capitals.
    pub(super) separators: Vec<String>,
}

/// The statement that the cursor is in.
#[derive(Debug)]
pub(super) struct Scan {
    pub(super) place: Place,
    pub(super) position: Position,
    pub(super) call: Option<Call>,
    /// What stands before the dot before the cursor.
    pub(super) qualifier: Vec<Part>,
    /// What is written of the name at the cursor.
    pub(super) prefix: String,
    pub(super) in_quotes: bool,
    /// The bytes that a chosen name replaces.
    pub(super) replace: Range<usize>,
    pub(super) sources: Vec<Source>,
    /// The names that WITH gives to queries.
    pub(super) ctes: Vec<String>,
}

pub(super) fn is_word_char(value: char) -> bool {
    value.is_alphanumeric() || value == '_' || value == '$'
}

/// How the text ends that was read.
enum Ending {
    Between,
    /// In a text or a comment that is not closed.
    InText,
    /// In a name whose quote is not closed.
    InQuotes(char),
}

/// Words that follow a table, and so are no other name for it.
const NOT_AN_ALIAS: [&str; 43] = [
    "as", "on", "using", "where", "join", "left", "right", "inner", "outer", "full", "cross", "natural", "lateral", "group", "order", "having",
    "limit", "offset", "fetch", "for", "union", "except", "intersect", "minus", "window", "qualify", "set", "values", "select", "returning",
    "sample", "tablesample", "pivot", "unpivot", "when", "from", "with", "connect", "start", "default", "update", "into", "asof",
];

/// Words after which there is something else than a table.
const CLAUSES: [&str; 22] = [
    "select", "where", "on", "using", "having", "group", "order", "by", "limit", "offset", "fetch", "set", "values", "union", "except",
    "intersect", "minus", "qualify", "window", "returning", "when", "with",
];

/// Reads `text` around the cursor, a byte position.
pub(super) fn scan(text: &str, cursor: usize, writing: Writing) -> Scan {
    let (mut before, ending) = tokens(text, 0..cursor, writing);
    let after = &text[cursor..];
    let mut replace = cursor..cursor;
    let mut rest = cursor;
    let at_cursor = match ending {
        Ending::InQuotes(quote) => {
            // The quote belongs to the name at the cursor when there is a last one without another to its left.
            let line = after.split('\n').next().unwrap_or_default();
            if let Some(end) = line.find(quote).filter(|_| line.matches(quote).count() % 2 == 1) {
                rest += end + quote.len_utf8();
                replace.end = rest;
            }
            before.pop()
        }
        _ => {
            let word = before.pop_if(|token| token.kind == Kind::Word && token.at.end == cursor);
            if word.is_some() {
                rest += after.find(|value| !is_word_char(value)).unwrap_or(after.len());
            }
            word
        }
    };
    if let Some(token) = &at_cursor {
        replace.start = token.at.start;
    }
    let statement = before.iter().rposition(|token| token.kind == Kind::End).map_or(0, |end| end + 1);
    before.drain(..statement);

    let (after, _) = tokens(text, rest..text.len(), writing);
    let mut all = before.clone();
    all.extend(at_cursor.clone());
    all.extend(after.into_iter().take_while(|token| token.kind != Kind::End));

    let call = call(&before);
    let qualifier = qualifier(&mut before, replace.start);
    Scan {
        position: position(&before),
        call,
        place: if matches!(ending, Ending::InText) { Place::Text } else { place(&before) },
        qualifier,
        prefix: at_cursor.map(|token| token.text).unwrap_or_default(),
        in_quotes: matches!(ending, Ending::InQuotes(_)),
        replace,
        sources: sources(&all),
        ctes: ctes(&all),
    }
}

fn tokens(text: &str, range: Range<usize>, writing: Writing) -> (Vec<Token>, Ending) {
    let mut found: Vec<Token> = Vec::new();
    let mut at = range.start;
    while let Some(first) = text[at..range.end].chars().next() {
        let left = &text[at..range.end];
        let from = at;
        let mut add = |kind, text: String, length: usize| {
            found.push(Token { kind, text, at: from..from + length });
            length
        };
        at += match first {
            _ if first.is_whitespace() => first.len_utf8(),
            _ if left.starts_with("--") || (first == '#' && writing.hash_comments) => match left.find('\n') {
                Some(end) => end,
                None => return (found, Ending::InText),
            },
            '/' if left.starts_with("/*") => match left[2..].find("*/") {
                Some(end) => end + 4,
                None => return (found, Ending::InText),
            },
            '\'' => match closing(left, '\'') {
                Some((_, length)) => add(Kind::Value, String::new(), length),
                None => return (found, Ending::InText),
            },
            '"' if writing.double_quotes_are_text => match closing(left, '"') {
                Some((_, length)) => add(Kind::Value, String::new(), length),
                None => return (found, Ending::InText),
            },
            '"' | '`' | '[' if first != '[' || starts_name_in_brackets(&text[range.start..at], left) => {
                let quote = if first == '[' { ']' } else { first };
                // A name does not go on in the next line, so that one open quote does not hide all that follows.
                let line = left.split('\n').next().unwrap_or(left);
                match closing(line, quote) {
                    Some((name, length)) => add(Kind::Quoted, name, length),
                    None => {
                        let length = add(Kind::Quoted, line[1..].to_owned(), line.len());
                        if line.len() == left.len() {
                            return (found, Ending::InQuotes(quote));
                        }
                        length
                    }
                }
            }
            '?' if left.get(..10).is_some_and(|marker| marker.eq_ignore_ascii_case("??schema??")) => add(Kind::SelectedSchema, String::new(), 10),
            '?' => {
                // A prompt, `??name??`, or the place of a value.
                let name = left.strip_prefix("??").and_then(|rest| rest.split_once("??")).map(|(name, _)| name);
                let length = name.filter(|name| !name.is_empty() && name.chars().all(is_word_char)).map_or(1, |name| name.len() + 4);
                add(Kind::Value, String::new(), length)
            }
            '.' => add(Kind::Dot, String::new(), 1),
            ',' => add(Kind::Comma, String::new(), 1),
            '(' => add(Kind::Open, String::new(), 1),
            ')' => add(Kind::Close, String::new(), 1),
            ';' => add(Kind::End, String::new(), 1),
            _ if first.is_ascii_digit() => {
                let length = left.find(|value| !is_word_char(value) && value != '.').unwrap_or(left.len());
                add(Kind::Value, String::new(), length)
            }
            _ if is_word_char(first) => {
                let length = left.find(|value| !is_word_char(value)).unwrap_or(left.len());
                add(Kind::Word, left[..length].to_owned(), length)
            }
            _ => add(Kind::Other, String::new(), first.len_utf8()),
        };
    }
    (found, Ending::Between)
}

/// What is between the quote that `text` starts with and the one that closes it, and the length with both. A doubled
/// quote stands for one.
fn closing(text: &str, quote: char) -> Option<(String, usize)> {
    let mut name = String::new();
    let mut values = text.char_indices().skip(1).peekable();
    while let Some((at, value)) = values.next() {
        if value != quote {
            name.push(value);
        } else if values.next_if(|(_, next)| *next == quote).is_some() {
            name.push(quote);
        } else {
            return Some((name, at + quote.len_utf8()));
        }
    }
    None
}

/// Whether a bracket encloses a name, and not a position in a list.
fn starts_name_in_brackets(before: &str, from: &str) -> bool {
    !before.ends_with(|value: char| is_word_char(value) || ")]\"`".contains(value))
        && from[1..].chars().next().is_none_or(|value| value.is_alphabetic() || value == '_')
}

/// Takes the names with dots that end at `cursor` from the end of `tokens`.
fn qualifier(tokens: &mut Vec<Token>, cursor: usize) -> Vec<Part> {
    let mut parts = Vec::new();
    let mut end = cursor;
    while let [.., name, dot] = tokens.as_slice()
        && dot.kind == Kind::Dot
        && dot.at.end == end
        && name.is_name()
        && name.at.end == dot.at.start
    {
        end = name.at.start;
        parts.push(part(name));
        tokens.truncate(tokens.len() - 2);
    }
    parts.reverse();
    parts
}

fn part(token: &Token) -> Part {
    match token.kind {
        Kind::SelectedSchema => Part::SelectedSchema,
        _ => Part::Name(token.text.clone(), token.kind == Kind::Quoted),
    }
}

/// Whether the name at `index` belongs to one before it. After a space it does not, as the name after the dot may still
/// be missing: `select o. from orders o`.
fn follows_dot(tokens: &[Token], index: usize) -> bool {
    index > 0 && tokens[index - 1].kind == Kind::Dot && tokens[index - 1].at.end == tokens[index].at.start
}

/// What belongs after `tokens`.
fn place(tokens: &[Token]) -> Place {
    let mut depth = 0;
    let mut comma = None;
    for (index, token) in tokens.iter().enumerate().rev() {
        match token.kind {
            Kind::Close => depth += 1,
            Kind::Open if depth > 0 => depth -= 1,
            // A subquery can start where a table can.
            Kind::Open if index + 1 == tokens.len() => {
                return if place(&tokens[..index]) == Place::Table { Place::Table } else { Place::Expression };
            }
            Kind::Open => return Place::Expression,
            _ if depth > 0 => {}
            Kind::Comma => comma = comma.or(Some(index)),
            Kind::Word if follows_dot(tokens, index) => {}
            Kind::Word if token.is(&["update", "into"]) => {
                return if index + 1 == tokens.len() { Place::Table } else { Place::Expression };
            }
            Kind::Word if token.is(&["from", "join"]) => {
                let written = &tokens[comma.unwrap_or(index) + 1..];
                if written.is_empty() {
                    return Place::Table;
                }
                let (_, length) = source(written);
                let follows = &written[length.min(written.len())..];
                let renames = follows.is_empty() || (follows.len() == 1 && follows[0].is(&["as"]));
                return if length > 0 && renames { Place::Alias } else { Place::Expression };
            }
            Kind::Word if token.is(&CLAUSES) => return Place::Expression,
            _ => {}
        }
    }
    Place::Expression
}

/// Words that are followed by a value, or that start or end a part of a query, so that they are no value themselves.
const NO_VALUE: [&str; 49] = [
    "all", "and", "any", "as", "asc", "between", "by", "case", "cross", "desc", "distinct", "else", "escape", "except", "exists", "fetch", "from",
    "full", "group", "having", "ilike", "in", "inner", "intersect", "into", "is", "join", "left", "like", "limit", "not", "offset", "on", "or",
    "order", "outer", "over", "partition", "qualify", "right", "select", "set", "then", "union", "using", "values", "when", "where", "with",
];

fn position(tokens: &[Token]) -> Position {
    let after_value = tokens.last().is_some_and(|last| match last.kind {
        Kind::Quoted | Kind::SelectedSchema | Kind::Close | Kind::Value => true,
        // A name or type follows AS.
        Kind::Word => !last.is(&NO_VALUE) || last.is(&["as"]) || follows_dot(tokens, tokens.len() - 1),
        _ => false,
    });
    let mut is_nested = false;
    let at = |clause, is_nested| Position { clause, is_nested, after_value };
    let (mut depth, mut cases) = (0, 0);
    for (index, token) in tokens.iter().enumerate().rev() {
        match token.kind {
            Kind::Close => depth += 1,
            Kind::Open if depth > 0 => depth -= 1,
            Kind::Open => {
                if index > 0 && tokens[index - 1].is(&["over"]) {
                    return at(Clause::Window, false);
                }
                // A query can start here, but not after the name of a function.
                if index + 1 == tokens.len() && !names_function(tokens, index) {
                    return at(Clause::Start, false);
                }
                is_nested = true;
            }
            _ if depth > 0 => {}
            Kind::Word if follows_dot(tokens, index) => {}
            Kind::Word if token.is(&["end"]) => cases += 1,
            Kind::Word if token.is(&["case"]) => {
                if cases == 0 {
                    return at(Clause::Other, is_nested);
                }
                cases -= 1;
            }
            _ if cases > 0 => {}
            Kind::Word => {
                let clause = match token.text.to_ascii_lowercase().as_str() {
                    "select" => Clause::Select,
                    // Between the brackets of `extract(year from …)` there is no table.
                    "from" if !names_tables(tokens, index) => continue,
                    "from" | "join" => Clause::From,
                    "on" | "using" => Clause::On,
                    "where" => Clause::Where,
                    "group" if !is_nested => Clause::Group,
                    "having" | "qualify" => Clause::Having,
                    "order" if !is_nested => Clause::Order,
                    "limit" | "offset" | "fetch" => Clause::Limit,
                    "when" => Clause::When,
                    "union" | "except" | "intersect" | "minus" => Clause::Start,
                    // The query comes after the last of the named ones.
                    "with" if tokens.last().is_some_and(|last| last.kind == Kind::Close) => return Position { clause: Clause::Start, is_nested, after_value: false },
                    "then" | "else" | "with" | "set" | "values" | "update" | "into" | "insert" | "delete" => Clause::Other,
                    _ => continue,
                };
                return at(clause, is_nested);
            }
            _ => {}
        }
    }
    at(Clause::Start, is_nested)
}

/// Whether the bracket at `index` belongs to the name of a function before it.
fn names_function(tokens: &[Token], index: usize) -> bool {
    index > 0 && tokens[index - 1].kind == Kind::Word && (!tokens[index - 1].is(&NO_VALUE) || (tokens[index - 1].is(&["left", "right"]) && tokens[index - 1].at.end == tokens[index].at.start))
}

/// The innermost function that is not closed yet.
fn call(tokens: &[Token]) -> Option<Call> {
    let mut depth = 0;
    let mut separators = Vec::new();
    for (index, token) in tokens.iter().enumerate().rev() {
        match token.kind {
            Kind::Close => depth += 1,
            Kind::Open if depth > 0 => depth -= 1,
            Kind::Open if names_function(tokens, index) => {
                separators.reverse();
                return Some(Call { name: tokens[index - 1].text.clone(), at: tokens[index - 1].at.start, separators });
            }
            // Brackets within an argument.
            Kind::Open => separators.clear(),
            _ if depth > 0 => {}
            Kind::Word if token.is(&["select"]) => return None,
            Kind::Word if !follows_dot(tokens, index) => separators.push(token.text.to_ascii_uppercase()),
            Kind::Comma => separators.push(String::from(",")),
            _ => {}
        }
    }
    None
}

/// The table or subquery that `tokens` start with, without another name for it, and how many tokens that takes.
fn source(tokens: &[Token]) -> (Vec<Part>, usize) {
    let mut at = tokens.iter().take_while(|token| token.is(&["lateral", "only"])).count();
    let mut name = Vec::new();
    if tokens.get(at).is_some_and(|token| token.is_name() && !token.is(&NOT_AN_ALIAS)) {
        name.push(part(&tokens[at]));
        at += 1;
        while let [dot, rest @ ..] = &tokens[at..]
            && dot.kind == Kind::Dot
            && dot.at.start == tokens[at - 1].at.end
        {
            let Some(next) = rest.first().filter(|next| next.is_name() && next.at.start == dot.at.end) else {
                // The table is still to be written.
                return (Vec::new(), at + 1);
            };
            name.push(part(next));
            at += 2;
        }
    }
    if tokens.get(at).is_some_and(|token| token.kind == Kind::Open) {
        // A subquery, or what is given to a function.
        name.clear();
        at += after_brackets(&tokens[at..]);
    }
    (name, at)
}

/// How many tokens there are up to the bracket that closes the first one.
fn after_brackets(tokens: &[Token]) -> usize {
    let mut depth = 0;
    for (index, token) in tokens.iter().enumerate() {
        match token.kind {
            Kind::Open => depth += 1,
            Kind::Close => depth -= 1,
            _ => {}
        }
        if depth == 0 {
            return index + 1;
        }
    }
    tokens.len()
}

/// Whether the FROM at `index` is followed by tables, and not by a value as in `extract(year from sold)`, `trim(both from
/// name)` and `a is distinct from b`.
fn names_tables(tokens: &[Token], index: usize) -> bool {
    if let [.., before, distinct] = &tokens[..index]
        && distinct.is(&["distinct"])
        && before.is(&["is", "not"])
    {
        return false;
    }
    let mut depth = 0;
    for at in (0..index).rev() {
        match tokens[at].kind {
            Kind::Close => depth += 1,
            Kind::Open if depth > 0 => depth -= 1,
            Kind::Open => return tokens[at + 1].kind == Kind::Open || tokens[at + 1].is(&["select", "with", "from", "delete"]),
            _ => {}
        }
    }
    true
}

fn sources(tokens: &[Token]) -> Vec<Source> {
    let mut found = Vec::new();
    for (index, token) in tokens.iter().enumerate() {
        if !token.is(&["from", "join", "update", "into"]) || follows_dot(tokens, index) || (token.is(&["from"]) && !names_tables(tokens, index)) {
            continue;
        }
        let mut at = index + 1;
        loop {
            let (name, length) = source(&tokens[at..]);
            if length == 0 {
                break;
            }
            at += length;
            at += usize::from(tokens.get(at).is_some_and(|token| token.is(&["as"])));
            let alias = tokens
                .get(at)
                .filter(|token| matches!(token.kind, Kind::Word | Kind::Quoted) && !token.is(&NOT_AN_ALIAS))
                .map(|token| token.text.clone());
            at += usize::from(alias.is_some());
            if !name.is_empty() || alias.is_some() {
                found.push(Source { name, alias });
            }
            if !tokens.get(at).is_some_and(|token| token.kind == Kind::Comma) {
                break;
            }
            at += 1;
        }
    }
    found
}

fn ctes(tokens: &[Token]) -> Vec<String> {
    let mut found = Vec::new();
    for (index, _) in tokens.iter().enumerate().filter(|(_, token)| token.is(&["with"])) {
        let mut at = index + 1 + usize::from(tokens.get(index + 1).is_some_and(|token| token.is(&["recursive"])));
        while let Some(name) = tokens.get(at).filter(|token| matches!(token.kind, Kind::Word | Kind::Quoted)) {
            at += 1;
            // The names of its columns may come first.
            if tokens.get(at).is_some_and(|token| token.kind == Kind::Open) {
                at += after_brackets(&tokens[at..]);
            }
            if !tokens.get(at).is_some_and(|token| token.is(&["as"])) {
                break;
            }
            found.push(name.text.clone());
            at += 1;
            at += tokens[at..].iter().take_while(|token| token.is(&["not", "materialized"])).count();
            at += after_brackets(&tokens[at..]);
            if !tokens.get(at).is_some_and(|token| token.kind == Kind::Comma) {
                break;
            }
            at += 1;
        }
    }
    found
}
