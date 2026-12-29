use sqlparser::ast::{BinaryOperator, Expr, UnaryOperator};
use sqlparser::dialect::{Dialect, Precedence, SQLiteDialect};
use sqlparser::keywords::Keyword;
use sqlparser::parser::{Parser, ParserError};

use super::{delegate, is_word};

/// SQLite with GLOB, NOT MATCH, NOT REGEXP, and IS between any values.
#[derive(Debug)]
pub(super) struct Sqlite;

impl Dialect for Sqlite {
    delegate!(SQLiteDialect {} => supports_filter_during_aggregation, supports_start_transaction_modifier, supports_in_empty_list, supports_limit_comma,
        supports_asc_desc_in_column_definition, supports_dollar_placeholder, supports_notnull_operator, supports_comma_separated_trim);

    fn parse_infix(&self, parser: &mut Parser, left: &Expr, precedence: u8) -> Option<Result<Expr, ParserError>> {
        let parse = |parser: &mut Parser, op, is_negated: bool| {
            let right = Box::new(parser.parse_subexpr(precedence)?);
            let found = Expr::BinaryOp { left: Box::new(left.clone()), op, right };
            Ok(if is_negated { Expr::UnaryOp { op: UnaryOperator::Not, expr: Box::new(found) } } else { found })
        };
        let is_negated = is_word(parser, 0, "NOT");
        for (word, op) in [("GLOB", BinaryOperator::Custom(String::from("GLOB"))), ("MATCH", BinaryOperator::Match), ("REGEXP", BinaryOperator::Regexp)] {
            if is_word(parser, usize::from(is_negated), word) {
                (0..=usize::from(is_negated)).for_each(|_| parser.advance_token());
                return Some(parse(parser, op, is_negated));
            }
        }
        if is_word(parser, 0, "IS") {
            let is_negated = is_word(parser, 1, "NOT");
            let value = 1 + usize::from(is_negated);
            if ["NULL", "TRUE", "FALSE", "DISTINCT"].iter().any(|word| is_word(parser, value, word)) {
                return None;
            }
            (0..value).for_each(|_| parser.advance_token());
            return Some(parse(parser, BinaryOperator::Eq, is_negated));
        }
        None
    }

    fn get_next_precedence(&self, parser: &Parser) -> Option<Result<u8, ParserError>> {
        let first = usize::from(is_word(parser, 0, "NOT"));
        let is_like = ["GLOB", "MATCH", "REGEXP"].iter().any(|word| is_word(parser, first, word));
        is_like.then(|| Ok(self.prec_value(Precedence::Like)))
    }

    fn is_column_alias(&self, keyword: &Keyword, parser: &mut Parser) -> bool {
        SQLiteDialect {}.is_column_alias(keyword, parser)
    }
}
