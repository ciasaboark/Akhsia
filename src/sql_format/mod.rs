//! Lays SQL out so that it is easy to read. Only the space between words changes, the case of keywords if that is wanted,
//! and where long comments are wrapped.
//!
//! It takes five steps, each in its own file: [`pieces`] cuts the text up, [`spacing`] says where spaces go, [`tree`] finds
//! the clauses, [`layout`] says where lines can be broken, and [`document`] writes them. At the end the result is cut up
//! and parsed again and compared with the original, so that a mistake here leaves a query as it was.

mod document;
mod layout;
mod options;
mod pieces;
mod spacing;
#[cfg(test)]
mod tests;
mod tree;

pub(crate) use options::FormatOptions;
use options::Case;

use crate::sql_dialects::SqlDialect;

/// How many words and signs SQL can have for the parser to compare it as well.
const MOST_PARSED: usize = 20_000;
/// Only what is used of it takes memory.
const COMPARE_STACK: usize = 256 * 1024 * 1024;

/// Why SQL was left as it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum FormatError {
    Unreadable { message: String, line: u64 },
    TooDeep,
    /// A mistake in the formatter.
    Changed,
}

impl std::fmt::Display for FormatError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unreadable { message, line } => write!(formatter, "This SQL cannot be formatted. Line {line}: {message}."),
            Self::TooDeep => formatter.write_str("This SQL cannot be formatted, as it has too many brackets inside each other."),
            Self::Changed => formatter.write_str("This SQL was not formatted, because that would have changed its meaning."),
        }
    }
}

impl std::error::Error for FormatError {}

pub(crate) fn format(sql: &str, dialect: &SqlDialect, options: &FormatOptions) -> Result<String, FormatError> {
    let mut found = pieces::read(sql, dialect)?;
    let content = pieces::content(&found);
    spacing::apply(&mut found, dialect, options);
    let (statements, end) = tree::build(found, dialect)?;
    let printer = document::Printer { line_width: options.line_width, indentation: options.indentation, indent_width: options.indent_width };
    let formatted = printer.print(&layout::lay_out(&statements, &end, options));
    let is_same = pieces::read(&formatted, dialect).is_ok_and(|pieces| pieces::content(&pieces) == content);
    let is_small = content.0.len() <= MOST_PARSED;
    if is_same && (!is_small || is_understood_the_same(sql, &formatted, dialect, options)) { Ok(formatted) } else { Err(FormatError::Changed) }
}

/// Whether the parser takes both for the same. What it cannot read in the first place is not for it to judge.
fn is_understood_the_same(sql: &str, formatted: &str, dialect: &SqlDialect, options: &FormatOptions) -> bool {
    let compare = || {
        let parsed = |sql: &str| sqlparser::parser::Parser::parse_sql(dialect.checker.dialect().as_ref(), &pieces::without_prompts(&dialect.checker.readable(sql))).ok();
        let Some(before) = parsed(sql) else { return true };
        // It tells names apart by their case.
        let has_same_case = options.keyword_case == Case::Unchanged && options.function_case == Case::Unchanged;
        parsed(formatted).is_some_and(|after| !has_same_case || before == after)
    };
    // Thousands of conditions are as many steps inside each other for the parser.
    std::thread::scope(|scope| {
        let thread = std::thread::Builder::new().name(String::from("sql-format")).stack_size(COMPARE_STACK).spawn_scoped(scope, compare);
        thread.is_ok_and(|thread| thread.join().unwrap_or(false))
    })
}

/// The place in `formatted` that has as much text before it as `at` has in `sql`, both in characters.
pub(crate) fn same_place(sql: &str, at: usize, formatted: &str) -> usize {
    let before = sql.chars().take(at).filter(|value| !value.is_whitespace()).count();
    let mut places = formatted.chars().enumerate().filter(|(_, value)| !value.is_whitespace()).map(|(at, _)| at + 1);
    if before == 0 { 0 } else { places.nth(before - 1).unwrap_or(formatted.chars().count()) }
}
