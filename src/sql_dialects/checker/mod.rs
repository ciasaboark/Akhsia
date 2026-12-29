//! The rules with which the SQL of a dialect is checked.

use sqlparser::dialect::{
    BigQueryDialect, DatabricksDialect, Dialect, GenericDialect, HiveDialect, MsSqlDialect, OracleDialect, PostgreSqlDialect,
    SnowflakeDialect, SparkSqlDialect, TeradataDialect,
};

use sqlparser::parser::Parser;
use sqlparser::tokenizer::Token;

use super::Checker;

mod mysql;
mod own;
mod readable;
mod sqlite;

/// Passes what a dialect of the parser says on, for one that only adds to it. The parser also asks for the type of a
/// dialect, so this gives that of the other one.
macro_rules! delegate {
    ($base:expr => $($switch:ident),* $(,)?) => {
        fn dialect(&self) -> std::any::TypeId {
            std::any::Any::type_id(&$base)
        }

        fn is_delimited_identifier_start(&self, first: char) -> bool {
            $base.is_delimited_identifier_start(first)
        }

        fn identifier_quote_style(&self, name: &str) -> Option<char> {
            $base.identifier_quote_style(name)
        }

        fn is_identifier_start(&self, first: char) -> bool {
            $base.is_identifier_start(first)
        }

        fn is_identifier_part(&self, value: char) -> bool {
            $base.is_identifier_part(value)
        }

        fn parse_statement(&self, parser: &mut Parser) -> Option<Result<sqlparser::ast::Statement, sqlparser::parser::ParserError>> {
            $base.parse_statement(parser)
        }

        $(fn $switch(&self) -> bool {
            $base.$switch()
        })*
    };
}
use delegate;

/// Whether the word `ahead` tokens after the parser's place is `word`, without quotes.
fn is_word(parser: &Parser, ahead: usize, word: &str) -> bool {
    matches!(&parser.peek_nth_token_ref(ahead).token, Token::Word(found) if found.quote_style.is_none() && found.value.eq_ignore_ascii_case(word))
}

impl Checker {
    pub(crate) fn dialect(self) -> Box<dyn Dialect> {
        match self {
            Self::Access => Box::new(own::ACCESS),
            Self::AdaptiveServer => Box::new(own::AdaptiveServer),
            Self::Bigquery => Box::new(BigQueryDialect {}),
            Self::Databricks => Box::new(DatabricksDialect {}),
            Self::Db2 => Box::new(own::DB2),
            Self::Filemaker => Box::new(own::FILEMAKER),
            Self::Firebird => Box::new(own::FIREBIRD),
            Self::Generic => Box::new(GenericDialect {}),
            Self::Hana => Box::new(own::HANA),
            Self::Hive => Box::new(HiveDialect {}),
            Self::Informix => Box::new(own::INFORMIX),
            Self::Mssql => Box::new(MsSqlDialect {}),
            Self::Mysql => Box::new(mysql::Mysql),
            Self::Oracle => Box::new(OracleDialect {}),
            Self::Postgresql => Box::new(PostgreSqlDialect {}),
            Self::Snowflake => Box::new(SnowflakeDialect {}),
            Self::Spark => Box::new(SparkSqlDialect {}),
            Self::Sqlite => Box::new(sqlite::Sqlite),
            Self::Teradata => Box::new(TeradataDialect {}),
        }
    }
}
