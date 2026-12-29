use sqlparser::ast::{BinaryOperator, Expr, Ident, Statement, UnaryOperator};
use sqlparser::dialect::{Dialect, MsSqlDialect, Precedence};
use sqlparser::keywords::Keyword;
use sqlparser::parser::{Parser, ParserError};
use sqlparser::tokenizer::Token;

use super::{delegate, is_word};

/// Rules for a database that the parser has none for: standard SQL and what is said here.
#[derive(Debug, Default)]
pub(super) struct Own {
    /// What starts a name in quotes.
    quotes: &'static [char],
    /// Words between two values, as LIKE is.
    operators: &'static [&'static [&'static str]],
    /// What can end a query. A `#` stands for a number.
    endings: &'static [&'static [&'static str]],
    /// `SELECT FIRST 5 SKIP 10 …`
    has_first_rows: bool,
    /// `created + 3 DAYS`
    has_durations: bool,
    /// `CURRENT DATE` and `CURRENT YEAR TO SECOND`
    has_current: bool,
    has_connect_by: bool,
}

pub(super) const DB2: Own = Own {
    quotes: &['"'],
    operators: &[&["CONCAT"]],
    endings: &[&["WITH", "UR"], &["WITH", "CS"], &["WITH", "RS"], &["WITH", "RR"], &["OPTIMIZE", "FOR", "#", "ROWS"]],
    has_first_rows: false,
    has_durations: true,
    has_current: true,
    has_connect_by: true,
};

pub(super) const INFORMIX: Own = Own {
    quotes: &['"'],
    operators: &[&["MATCHES"], &["UNITS"]],
    endings: &[],
    has_first_rows: true,
    has_durations: false,
    has_current: true,
    has_connect_by: true,
};

pub(super) const HANA: Own = Own {
    quotes: &['"'],
    operators: &[&["LIKE_REGEXPR"]],
    endings: &[&["WITH", "RANGE_RESTRICTION"]],
    has_first_rows: false,
    has_durations: false,
    has_current: false,
    has_connect_by: false,
};

pub(super) const FIREBIRD: Own = Own {
    quotes: &['"'],
    operators: &[&["CONTAINING"], &["STARTING", "WITH"], &["STARTING"]],
    endings: &[&["ROWS", "#", "TO", "#"], &["ROWS", "#"], &["WITH", "LOCK"]],
    has_first_rows: true,
    has_durations: false,
    has_current: false,
    has_connect_by: false,
};

pub(super) const ACCESS: Own = Own {
    quotes: &['[', '`', '"'],
    operators: &[],
    endings: &[&["WITH", "OWNERACCESS", "OPTION"]],
    has_first_rows: false,
    has_durations: false,
    has_current: false,
    has_connect_by: false,
};

pub(super) const FILEMAKER: Own =
    Own { quotes: &['"'], operators: &[], endings: &[], has_first_rows: false, has_durations: false, has_current: false, has_connect_by: false };

const UNITS: [&str; 14] =
    ["YEAR", "YEARS", "MONTH", "MONTHS", "DAY", "DAYS", "HOUR", "HOURS", "MINUTE", "MINUTES", "SECOND", "SECONDS", "MICROSECOND", "MICROSECONDS"];

fn is_unit(parser: &Parser, ahead: usize) -> bool {
    UNITS.iter().any(|unit| is_word(parser, ahead, unit))
}

fn skip(parser: &mut Parser, count: usize) {
    (0..count).for_each(|_| parser.advance_token());
}

impl Own {
    /// How many tokens at the parser's place are one of `phrases`.
    fn length_of(phrases: &[&[&str]], parser: &Parser, first: usize) -> Option<usize> {
        let is_there = |(index, word): (usize, &&str)| match *word {
            "#" => matches!(parser.peek_nth_token_ref(first + index).token, Token::Number(..) | Token::Placeholder(_)),
            word => is_word(parser, first + index, word),
        };
        phrases.iter().find(|phrase| phrase.iter().enumerate().all(is_there)).map(|phrase| phrase.len())
    }

    /// The operator at the parser's place, with the NOT before it.
    fn operator(&self, parser: &Parser) -> Option<(usize, bool)> {
        let is_negated = is_word(parser, 0, "NOT");
        Self::length_of(self.operators, parser, usize::from(is_negated)).map(|length| (length + usize::from(is_negated), is_negated))
    }

    /// The length of a unit at the parser's place, such as the one in `3 DAYS` or `CURRENT YEAR TO SECOND`.
    fn unit(&self, parser: &Parser) -> Option<usize> {
        if is_word(parser, 0, "TO") && is_unit(parser, 1) && self.has_current {
            return Some(2);
        }
        (self.has_durations && is_unit(parser, 0)).then_some(1)
    }
}

impl Dialect for Own {
    fn is_delimited_identifier_start(&self, first: char) -> bool {
        self.quotes.contains(&first)
    }

    fn is_identifier_start(&self, first: char) -> bool {
        first.is_alphabetic() || "_@#".contains(first)
    }

    fn is_identifier_part(&self, value: char) -> bool {
        value.is_alphanumeric() || "_@#$".contains(value)
    }

    fn supports_group_by_expr(&self) -> bool {
        true
    }

    fn supports_filter_during_aggregation(&self) -> bool {
        true
    }

    fn supports_connect_by(&self) -> bool {
        self.has_connect_by
    }

    fn supports_window_function_null_treatment_arg(&self) -> bool {
        true
    }

    fn supports_parens_around_table_factor(&self) -> bool {
        true
    }

    fn allow_extract_custom(&self) -> bool {
        true
    }

    fn supports_boolean_literals(&self) -> bool {
        true
    }

    fn is_table_factor_alias(&self, is_explicit: bool, keyword: &Keyword, parser: &mut Parser) -> bool {
        is_explicit || (!matches!(keyword, Keyword::ROWS | Keyword::OPTIMIZE) && self.is_table_alias(keyword, parser))
    }

    fn parse_statement(&self, parser: &mut Parser) -> Option<Result<Statement, ParserError>> {
        let is_query = ["SELECT", "WITH"].iter().any(|word| is_word(parser, 0, word)) || parser.peek_token_ref().token == Token::LParen;
        if !is_query {
            return None;
        }
        let query = parser.parse_query();
        while let Some(length) = Self::length_of(self.endings, parser, 0) {
            skip(parser, length);
        }
        Some(query.map(Statement::Query))
    }

    fn parse_prefix(&self, parser: &mut Parser) -> Option<Result<Expr, ParserError>> {
        let is_count = |parser: &Parser| matches!(parser.peek_nth_token_ref(1).token, Token::Number(..) | Token::Placeholder(_));
        let mut is_counted = false;
        let is_select = matches!(&parser.get_current_token().token, Token::Word(word) if word.keyword == Keyword::SELECT);
        while self.has_first_rows && (is_select || is_counted) && ["FIRST", "SKIP"].iter().any(|word| is_word(parser, 0, word)) && is_count(parser) {
            skip(parser, 2);
            is_counted = true;
        }
        if is_counted {
            if ["DISTINCT", "UNIQUE", "ALL"].iter().any(|word| is_word(parser, 0, word)) {
                parser.advance_token();
            }
            return Some(parser.parse_wildcard_expr());
        }
        if self.has_current && is_word(parser, 0, "CURRENT") {
            let is_known = |word: &&str| is_word(parser, 1, word);
            if ["DATE", "TIME", "TIMESTAMP", "TIMEZONE", "SCHEMA", "USER", "SERVER"].iter().any(|word| is_known(&word)) {
                skip(parser, 2);
            } else if is_unit(parser, 1) && is_word(parser, 2, "TO") {
                skip(parser, 4);
            } else {
                return None;
            }
            return Some(Ok(Expr::Identifier(Ident::new("CURRENT"))));
        }
        None
    }

    fn parse_infix(&self, parser: &mut Parser, left: &Expr, precedence: u8) -> Option<Result<Expr, ParserError>> {
        if let Some((length, is_negated)) = self.operator(parser) {
            skip(parser, length);
            let found = parser.parse_subexpr(precedence).map(|right| Expr::BinaryOp {
                left: Box::new(left.clone()),
                op: BinaryOperator::Custom(String::from("LIKE")),
                right: Box::new(right),
            });
            return Some(found.map(|found| if is_negated { Expr::UnaryOp { op: UnaryOperator::Not, expr: Box::new(found) } } else { found }));
        }
        let length = self.unit(parser)?;
        skip(parser, length);
        Some(Ok(left.clone()))
    }

    fn get_next_precedence(&self, parser: &Parser) -> Option<Result<u8, ParserError>> {
        if self.operator(parser).is_some() {
            return Some(Ok(self.prec_value(Precedence::Like)));
        }
        self.unit(parser).map(|_| Ok(self.prec_value(Precedence::DoubleColon)))
    }
}

/// SAP Adaptive Server, which is close to Microsoft SQL Server: it has `*=` and `=*` for outer joins.
#[derive(Debug)]
pub(super) struct AdaptiveServer;

impl AdaptiveServer {
    fn is_outer_join(parser: &Parser) -> bool {
        let tokens = [&parser.peek_nth_token_ref(0).token, &parser.peek_nth_token_ref(1).token];
        tokens == [&Token::Mul, &Token::Eq] || tokens == [&Token::Eq, &Token::Mul]
    }
}

impl Dialect for AdaptiveServer {
    delegate!(MsSqlDialect {} => convert_type_before_value, supports_dollar_as_money_prefix, supports_eq_alias_assignment, supports_start_transaction_modifier,
        supports_end_transaction_modifier, supports_set_stmt_without_operator, supports_nested_comments, supports_object_name_double_dot_notation);

    fn is_select_item_alias(&self, is_explicit: bool, keyword: &Keyword, parser: &mut Parser) -> bool {
        MsSqlDialect {}.is_select_item_alias(is_explicit, keyword, parser)
    }

    fn is_table_factor_alias(&self, is_explicit: bool, keyword: &Keyword, parser: &mut Parser) -> bool {
        MsSqlDialect {}.is_table_factor_alias(is_explicit, keyword, parser)
    }

    fn parse_infix(&self, parser: &mut Parser, left: &Expr, precedence: u8) -> Option<Result<Expr, ParserError>> {
        if !Self::is_outer_join(parser) {
            return None;
        }
        skip(parser, 2);
        let right = parser.parse_subexpr(precedence);
        Some(right.map(|right| Expr::BinaryOp { left: Box::new(left.clone()), op: BinaryOperator::Eq, right: Box::new(right) }))
    }

    fn get_next_precedence(&self, parser: &Parser) -> Option<Result<u8, ParserError>> {
        if Self::is_outer_join(parser) {
            return Some(Ok(self.prec_value(Precedence::Eq)));
        }
        MsSqlDialect {}.get_next_precedence(parser)
    }
}
