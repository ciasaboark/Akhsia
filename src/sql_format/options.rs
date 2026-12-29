/// How the SQL is to look. Nothing here can change what it means.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FormatOptions {
    pub(crate) indentation: Indentation,
    /// In characters. A tab counts as this many.
    pub(crate) indent_width: usize,
    /// Where lines are broken, as far as there is a place to do so.
    pub(crate) line_width: usize,
    /// How long a clause, `CASE` or subquery can be to stay on one line where [`Split::WhenLong`] or [`Wrap::WhenLong`]
    /// is chosen for it.
    pub(crate) one_line_width: usize,

    /// The fields after `SELECT`, `SET` and `RETURNING`.
    pub(crate) fields: Wrap,
    /// The lists of other clauses, such as `GROUP BY`.
    pub(crate) lists: Wrap,
    /// The arguments of functions, and other lists in brackets.
    pub(crate) arguments: Wrap,
    /// Lists in brackets that have only plain names and values, as often after `IN`.
    pub(crate) values: Wrap,
    /// Conditions that are joined by `AND` and `OR`.
    pub(crate) conditions: Split,
    pub(crate) cases: Split,
    pub(crate) subqueries: Split,

    /// Where a comma goes when a list is on several lines.
    pub(crate) commas: LinePlace,
    /// Where `AND` and `OR` go when conditions are on several lines.
    pub(crate) logical_operators: LinePlace,
    /// Whether the first of several items goes below its keyword, and not beside it.
    pub(crate) first_item_on_new_line: bool,
    pub(crate) indent_joins: bool,
    pub(crate) join_conditions_on_new_line: bool,
    pub(crate) semicolon_on_new_line: bool,

    pub(crate) spaces_around_operators: bool,
    pub(crate) spaces_in_brackets: bool,

    pub(crate) keyword_case: Case,
    /// Only for the functions of the database.
    pub(crate) function_case: Case,

    pub(crate) blank_lines_between_statements: usize,
    /// How many blank lines are kept before clauses and comments that have some.
    pub(crate) most_blank_lines: usize,
    /// How long a comment can be that has lines of its own, without its indentation. Nothing leaves them as they are.
    pub(crate) comment_width: Option<usize>,
}

impl Default for FormatOptions {
    fn default() -> Self {
        Self {
            indentation: Indentation::Spaces,
            indent_width: 4,
            line_width: 100,
            one_line_width: 60,
            fields: Wrap::WhenLong,
            lists: Wrap::WhenLong,
            arguments: Wrap::WhenLong,
            values: Wrap::Fill,
            conditions: Split::WhenLong,
            cases: Split::WhenLong,
            subqueries: Split::WhenLong,
            commas: LinePlace::End,
            logical_operators: LinePlace::Start,
            first_item_on_new_line: true,
            indent_joins: false,
            join_conditions_on_new_line: false,
            semicolon_on_new_line: false,
            spaces_around_operators: true,
            spaces_in_brackets: false,
            keyword_case: Case::Unchanged,
            function_case: Case::Unchanged,
            blank_lines_between_statements: 1,
            most_blank_lines: 1,
            comment_width: Some(100),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code, reason = "not all are used until there are settings for them")]
pub(crate) enum Indentation {
    Spaces,
    Tabs,
}

/// How a list is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code, reason = "not all are used until there are settings for them")]
pub(crate) enum Wrap {
    /// Each item on its own line, however short they are.
    Always,
    /// On one line if they fit, else each on its own.
    WhenLong,
    /// As many on each line as fit.
    Fill,
}

/// Whether something of several parts goes on several lines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code, reason = "not all are used until there are settings for them")]
pub(crate) enum Split {
    Always,
    WhenLong,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code, reason = "not all are used until there are settings for them")]
pub(crate) enum LinePlace {
    Start,
    End,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code, reason = "not all are used until there are settings for them")]
pub(crate) enum Case {
    Unchanged,
    Upper,
    Lower,
}

impl Case {
    pub(super) fn of(self, text: &str) -> String {
        match self {
            Self::Unchanged => text.to_owned(),
            Self::Upper => text.to_uppercase(),
            Self::Lower => text.to_lowercase(),
        }
    }
}
