//! The second step: where pieces that stay on one line have a space between them, and in which case words are written.
//! Where there is no rule, it stays as it was written, as that can mean something: `(+)`, `a:b::text`.

use super::options::FormatOptions;
use super::pieces::{Kind, Piece};
use crate::sql_dialects::{Checker, SqlDialect};

/// Keywords that brackets can follow without being the arguments of a function.
const BEFORE_BRACKETS: [&str; 34] = [
    "ALL", "AND", "ANY", "AS", "BETWEEN", "BY", "CASE", "ELSE", "EXCEPT", "EXISTS", "FILTER", "FROM", "GROUP", "HAVING", "IN", "INTERSECT", "INTO", "JOIN", "LIKE", "MINUS",
    "NOT", "ON", "OR", "OVER", "QUALIFY", "SELECT", "SET", "SOME", "THEN", "UNION", "USING", "VALUES", "WHEN", "WHERE",
];
/// Always between two values.
const BINARY: [&str; 18] = ["=", "==", "<>", "!=", "<", ">", "<=", ">=", "<=>", "||", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^="];
/// Between two values, or something else.
const MAYBE_BINARY: [&str; 8] = ["+", "-", "*", "/", "%", "&", "|", "^"];
/// Keywords that are values, so that a minus after them is not a sign.
const VALUES: [&str; 8] = ["NULL", "TRUE", "FALSE", "END", "LEVEL", "ROWNUM", "ROWID", "CURRENT_DATE"];

pub(super) fn apply(pieces: &mut [Piece], dialect: &SqlDialect, options: &FormatOptions) {
    let spaces: Vec<bool> = (0..pieces.len()).map(|at| at > 0 && is_spaced(pieces, at, dialect, options)).collect();
    let texts: Vec<Option<String>> = (0..pieces.len()).map(|at| cased(pieces, at, dialect, options)).collect();
    for ((piece, space), text) in pieces.iter_mut().zip(spaces).zip(texts) {
        piece.space = space;
        if let Some(text) = text {
            piece.text = text;
        }
    }
}

fn is_function(dialect: &SqlDialect, word: &str) -> bool {
    dialect.functions.iter().any(|function| function.name.eq_ignore_ascii_case(word))
}

/// Whether it is a part of a name with dots.
fn is_dotted(pieces: &[Piece], at: usize) -> bool {
    let is_dot = |at: Option<usize>| at.and_then(|at| pieces.get(at)).is_some_and(|piece| piece.kind == Kind::Period);
    is_dot(at.checked_sub(1)) || is_dot(Some(at + 1))
}

/// Whether there is a space before the piece `at`.
fn is_spaced(pieces: &[Piece], at: usize, dialect: &SqlDialect, options: &FormatOptions) -> bool {
    let (before, piece) = (&pieces[at - 1], &pieces[at]);
    let is_round = |piece: &Piece| matches!(piece.text.as_str(), "(" | ")");
    match (before.kind, piece.kind) {
        (_, Kind::Comma | Kind::Semicolon) => return false,
        (Kind::Comma, _) => return true,
        (Kind::Open, _) if is_round(before) => return false,
        (_, Kind::Close) if is_round(piece) => return false,
        (Kind::Word, Kind::Open) if is_round(piece) && !is_dotted(pieces, at - 1) => {
            if BEFORE_BRACKETS.contains(&before.word.as_str()) {
                return true;
            }
            if is_function(dialect, &before.word) {
                return false;
            }
        }
        _ => {}
    }
    let is_operator = is_binary(pieces, at, dialect) || is_binary(pieces, at - 1, dialect);
    if before.kind == Kind::Sign && piece.kind == Kind::Sign && !piece.space {
        // They can be one operator. `=-` is none.
        return is_operator && options.spaces_around_operators && matches!(before.text.as_str(), "=" | "<>" | "<=" | ">=" | "!=" | "<" | ">") && matches!(piece.text.as_str(), "+" | "-");
    }
    if is_operator {
        // Two signs together could become one, or a comment.
        return options.spaces_around_operators || (before.kind == Kind::Sign && piece.kind == Kind::Sign);
    }
    piece.space
}

fn is_binary(pieces: &[Piece], at: usize, dialect: &SqlDialect) -> bool {
    let piece = &pieces[at];
    if piece.kind != Kind::Sign || at == 0 {
        return false;
    }
    let (before, after) = (&pieces[at - 1], pieces.get(at + 1));
    let Some(after) = after else { return false };
    if BINARY.contains(&piece.text.as_str()) {
        return !matches!(before.kind, Kind::Open | Kind::Comma) && !matches!(after.kind, Kind::Close | Kind::Comma);
    }
    if !MAYBE_BINARY.contains(&piece.text.as_str()) {
        return false;
    }
    // Projects in BigQuery have names such as `my-project`.
    if dialect.checker == Checker::Bigquery && piece.text == "-" && !piece.space && !after.space {
        return false;
    }
    let is_keyword = |piece: &Piece| dialect.keywords.contains(&piece.word) && !VALUES.contains(&piece.word.as_str());
    let ends_value = match before.kind {
        Kind::Word => !is_keyword(before) || is_dotted(pieces, at - 1),
        kind => matches!(kind, Kind::Name | Kind::Value | Kind::Close),
    };
    let starts_value = match after.kind {
        Kind::Word => !is_keyword(after) || after.word == "CASE" || is_function(dialect, &after.word),
        Kind::Sign => matches!(after.text.as_str(), "+" | "-") && after.space,
        kind => matches!(kind, Kind::Name | Kind::Value | Kind::Open),
    };
    ends_value && starts_value
}

/// The piece `at` in the case that is wanted, where that is not the one it has.
fn cased(pieces: &[Piece], at: usize, dialect: &SqlDialect, options: &FormatOptions) -> Option<String> {
    let piece = &pieces[at];
    if piece.kind != Kind::Word || is_dotted(pieces, at) {
        return None;
    }
    let has_arguments = pieces.get(at + 1).is_some_and(|next| next.text == "(");
    let case = if has_arguments && !BEFORE_BRACKETS.contains(&piece.word.as_str()) && is_function(dialect, &piece.word) {
        options.function_case
    } else if dialect.keywords.contains(&piece.word) && !pieces.get(at.wrapping_sub(1)).is_some_and(|before| before.word == "AS" && !matches!(piece.word.as_str(), "SELECT" | "WITH")) {
        options.keyword_case
    } else {
        return None;
    };
    Some(case.of(&piece.text))
}

#[cfg(test)]
mod tests {
    use super::super::options::Case;
    use super::super::pieces;
    use super::*;
    use crate::sql_dialects;

    fn spaced(dialect: &str, sql: &str, options: &FormatOptions) -> String {
        let dialect = sql_dialects::named(dialect);
        let mut pieces = pieces::read(sql, dialect).unwrap();
        apply(&mut pieces, dialect, options);
        pieces.iter().map(|piece| format!("{}{}", if piece.space { " " } else { "" }, piece.text)).collect::<String>().trim_end().to_owned()
    }

    #[test]
    fn spaces_go_where_they_belong() {
        for (dialect, sql, expected) in [
            ("SQLite", "select a,b ,c from t where a=1 and b<>-1", "select a, b, c from t where a = 1 and b <> -1"),
            ("SQLite", "a*b+c/2-3 , -1, a - -1, a- -b, -a", "a * b + c / 2 - 3, -1, a - -1, a - -b, -a"),
            ("SQLite", "select count( * ),o.*, 2*(3), * from t", "select count(*), o.*, 2 * (3), * from t"),
            ("SQLite", "substr (a,1) in(1,2) and(b) my_own (1) other(2)", "substr(a, 1) in (1, 2) and (b) my_own (1) other(2)"),
            ("SQLite", "limit -1", "limit -1"),
            ("PostgreSQL", "a::int, b->>'x' ,c @>d, x[1:2], e||'f'", "a::int, b->>'x', c @>d, x[1:2], e || 'f'"),
            ("Oracle Database", "a=b(+) and c=:d", "a = b(+) and c = :d"),
            ("Microsoft SQL Server", "set @a+=1, b=N'x'", "set @a += 1, b = N'x'"),
            ("Google BigQuery", "from my-project.a.b where c - 1>2", "from my-project.a.b where c - 1 > 2"),
            ("Snowflake", "a:b.c::string", "a:b.c::string"),
            ("PostgreSQL", "a>=??b??", "a >= ??b??"),
            ("SQLite", "case when a then -1 end-1", "case when a then -1 end - 1"),
        ] {
            assert_eq!(spaced(dialect, sql, &FormatOptions::default()), expected);
        }
    }

    #[test]
    fn operators_can_be_without_spaces() {
        let options = FormatOptions { spaces_around_operators: false, ..Default::default() };
        // Two minus signs would start a comment.
        assert_eq!(spaced("SQLite", "a = 1 and b - -1 < c * 2", &options), "a=1 and b- -1<c*2");
    }

    #[test]
    fn only_keywords_and_functions_change_their_case() {
        let sql = "select Substr(Name, 1), o.Order, Mine(1) as Left from \"From\" o where a In (1)";
        let upper = FormatOptions { keyword_case: Case::Upper, ..Default::default() };
        assert_eq!(spaced("SQLite", sql, &upper), "SELECT Substr(Name, 1), o.Order, Mine(1) AS Left FROM \"From\" o WHERE a IN (1)");
        let functions = FormatOptions { function_case: Case::Lower, ..Default::default() };
        assert_eq!(spaced("SQLite", sql, &functions), "select substr(Name, 1), o.Order, Mine(1) as Left from \"From\" o where a In (1)");
    }
}
