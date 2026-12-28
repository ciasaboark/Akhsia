use sqlparser::ast::Expr;
use sqlparser::dialect::{Dialect, MySqlDialect};
use sqlparser::keywords::Keyword;
use sqlparser::parser::{Parser, ParserError};

use super::delegate;

/// MySQL with GROUP BY … WITH ROLLUP.
#[derive(Debug)]
pub(super) struct Mysql;

impl Dialect for Mysql {
    delegate!(MySqlDialect {} => supports_string_literal_backslash_escape, supports_string_literal_concatenation, ignores_wildcard_escapes,
        supports_numeric_prefix, supports_bitwise_shift_operators, supports_multiline_comment_hints, require_interval_qualifier, supports_limit_comma,
        supports_create_table_select, supports_insert_set, supports_user_host_grantee, supports_table_hints, requires_single_line_comment_whitespace,
        supports_match_against, supports_select_modifiers, supports_set_names, supports_comma_separated_set_assignments, supports_update_order_by,
        supports_data_type_signed_suffix, supports_cross_join_constraint, supports_double_ampersand_operator, supports_binary_kw_as_cast,
        supports_comment_optimizer_hint, supports_constraint_keyword_without_name, supports_key_column_option);

    fn supports_group_by_with_modifier(&self) -> bool {
        true
    }

    fn parse_infix(&self, parser: &mut Parser, left: &Expr, precedence: u8) -> Option<Result<Expr, ParserError>> {
        MySqlDialect {}.parse_infix(parser, left, precedence)
    }

    fn is_table_factor_alias(&self, explicit: bool, keyword: &Keyword, parser: &mut Parser) -> bool {
        MySqlDialect {}.is_table_factor_alias(explicit, keyword, parser)
    }
}
