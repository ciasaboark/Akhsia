//! What the dialects of SQL have in common and what sets them apart: names, keywords, combinations of them and functions.
//! Each has a file in this folder. `README.md` says how these are written.

use std::collections::BTreeSet;
use std::sync::LazyLock;

use serde::Deserialize;

mod checker;

/// What reports use that were written without a certain database in mind. Its keywords and combinations are part of all
/// dialects.
pub(crate) const GENERIC: &str = "Generic SQL";

/// The files, in the order in which drivers are compared with them.
const FILES: [(&str, &str); 22] = [
    ("generic", include_str!("generic.json")),
    ("sqlite", include_str!("sqlite.json")),
    ("postgresql", include_str!("postgresql.json")),
    ("mysql", include_str!("mysql.json")),
    ("snowflake", include_str!("snowflake.json")),
    ("mariadb", include_str!("mariadb.json")),
    ("mssql", include_str!("mssql.json")),
    ("azure_sql", include_str!("azure_sql.json")),
    ("fabric", include_str!("fabric.json")),
    ("oracle", include_str!("oracle.json")),
    ("spark", include_str!("spark.json")),
    ("databricks", include_str!("databricks.json")),
    ("hive", include_str!("hive.json")),
    ("bigquery", include_str!("bigquery.json")),
    ("db2", include_str!("db2.json")),
    ("informix", include_str!("informix.json")),
    ("teradata", include_str!("teradata.json")),
    ("hana", include_str!("hana.json")),
    ("ase", include_str!("ase.json")),
    ("firebird", include_str!("firebird.json")),
    ("access", include_str!("access.json")),
    ("filemaker", include_str!("filemaker.json")),
];

static ALL: LazyLock<Vec<SqlDialect>> = LazyLock::new(|| read(&FILES).unwrap_or_else(|error| panic!("{error}")));

/// One file.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    name: String,
    /// The dialect whose rules and functions this one shares, except for what is said here.
    extends: Option<String>,
    /// Where all this comes from.
    #[serde(rename = "documentation")]
    _documentation: Vec<String>,
    #[serde(default)]
    drivers: Vec<String>,
    #[serde(default)]
    servers: Vec<String>,
    checker: Option<Checker>,
    #[serde(default)]
    rules: Rules,
    #[serde(default)]
    keywords: Vec<String>,
    #[serde(default)]
    combinations: Vec<Combination>,
    /// Keywords, combinations and functions that this dialect does not have although it would get them from another.
    #[serde(default)]
    without: Vec<String>,
    #[serde(default)]
    functions: Vec<SqlFunction>,
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Rules {
    quotes: Option<Vec<Quotes>>,
    unquoted_names: Option<UnquotedNames>,
    dummy_table: Option<String>,
    hash_comments: Option<bool>,
}

/// What encloses a name that is not written plainly.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
pub(crate) enum Quotes {
    #[serde(rename = "\"")]
    Double,
    #[serde(rename = "`")]
    Backtick,
    #[serde(rename = "[]")]
    Brackets,
}

impl Quotes {
    /// Encloses `name`, so that nothing in it can end it.
    pub(crate) fn enclose(self, name: &str) -> String {
        let (open, close) = match self {
            Self::Double => ('"', '"'),
            Self::Backtick => ('`', '`'),
            Self::Brackets => ('[', ']'),
        };
        format!("{open}{}{close}", name.replace(close, &format!("{close}{close}")))
    }
}

/// What a database does to names that are not in quotes.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum UnquotedNames {
    #[default]
    Unchanged,
    ToUpper,
    ToLower,
}

/// The rules with which the SQL is checked.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Checker {
    Access,
    AdaptiveServer,
    Bigquery,
    Databricks,
    Db2,
    Filemaker,
    Firebird,
    #[default]
    Generic,
    Hana,
    Hive,
    Informix,
    Mssql,
    Mysql,
    Oracle,
    Postgresql,
    Snowflake,
    Spark,
    Sqlite,
    Teradata,
}

/// Several keywords that belong together.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Combination {
    pub(crate) text: String,
    #[serde(rename = "where")]
    pub(crate) spot: Spot,
}

/// Where in a query a combination is possible.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Spot {
    /// Where a query starts.
    Query,
    /// After a table, or after the condition of a join.
    Join,
    /// Where rows are put in groups: before HAVING.
    Group,
    /// Where another query can follow: before ORDER BY.
    Union,
    /// Where the rows are put in order: after all of these.
    Order,
    /// At the end, where the number of rows is limited.
    Limit,
    /// After a value in a condition.
    Test,
    /// Where a condition starts.
    Condition,
    /// Between the brackets of OVER.
    Window,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct SqlFunction {
    pub(crate) name: String,
    /// Nothing when they were not written down yet.
    pub(crate) args: Option<Vec<SqlArgument>>,
    pub(crate) returns: Option<String>,
    /// Whether it is written with brackets, also when nothing is in them.
    #[serde(default = "yes")]
    pub(crate) brackets: bool,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct SqlArgument {
    pub(crate) name: String,
    #[serde(rename = "type")]
    pub(crate) kind: Option<String>,
    #[serde(default)]
    pub(crate) optional: bool,
    /// Whether it can be given several times.
    #[serde(default)]
    pub(crate) repeats: bool,
    /// The word that stands before it in place of a comma.
    pub(crate) before: Option<String>,
}

fn yes() -> bool {
    true
}

/// All about one dialect, with what it shares with others.
#[derive(Clone, Debug)]
pub(crate) struct SqlDialect {
    pub(crate) name: String,
    /// Parts of the names of its ODBC drivers, and of its servers where the drivers are shared, in lower case.
    drivers: Vec<String>,
    servers: Vec<String>,
    pub(crate) checker: Checker,
    /// The first is used when names are written.
    pub(crate) quotes: Vec<Quotes>,
    pub(crate) unquoted_names: UnquotedNames,
    /// The table to read from when a query needs none.
    pub(crate) dummy_table: Option<String>,
    /// Whether `#` starts a comment.
    pub(crate) hash_comments: bool,
    /// In capitals.
    pub(crate) keywords: BTreeSet<String>,
    pub(crate) combinations: Vec<Combination>,
    pub(crate) functions: Vec<SqlFunction>,
}

impl SqlDialect {
    /// Encloses `name` in the quotes that this dialect uses.
    pub(crate) fn enclose(&self, name: &str) -> String {
        self.quotes.first().copied().unwrap_or(Quotes::Double).enclose(name)
    }
}

pub(crate) fn all() -> &'static [SqlDialect] {
    &ALL
}

/// The names of all dialects as a menu shows them: the generic one, and the others in alphabetical order.
pub(crate) fn names() -> Vec<&'static str> {
    let mut names: Vec<&str> = ALL.iter().map(|dialect| dialect.name.as_str()).collect();
    names[1..].sort_unstable_by_key(|name| name.to_lowercase());
    names
}

/// The dialect with this name, or the generic one, as a report can come from a newer version of the application.
pub(crate) fn named(name: &str) -> &'static SqlDialect {
    ALL.iter().find(|dialect| dialect.name == name).unwrap_or(&ALL[0])
}

/// The dialect that the database behind a driver speaks, if that can be told. Where several use the same driver, the
/// server's name decides.
pub(crate) fn of_connection(driver: &str, server: &str) -> Option<&'static SqlDialect> {
    let (driver, server) = (driver.to_lowercase(), server.to_lowercase());
    let fits = |dialect: &&SqlDialect| dialect.drivers.iter().any(|part| driver.contains(part));
    let by_server = ALL.iter().filter(fits).find(|dialect| dialect.servers.iter().any(|part| server.contains(part)));
    let usual = || ALL.iter().filter(fits).find(|dialect| dialect.servers.is_empty());
    by_server.or_else(usual).or_else(|| ALL.iter().find(fits))
}

fn read(files: &[(&str, &str)]) -> Result<Vec<SqlDialect>, String> {
    let mut all: Vec<SqlDialect> = Vec::new();
    for (file, text) in files {
        let found: File = serde_json::from_str(text).map_err(|error| format!("{file}.json: {error}"))?;
        let dialect = assemble(found, &all).map_err(|error| format!("{file}.json: {error}"))?;
        all.push(dialect);
    }
    Ok(all)
}

fn assemble(file: File, before: &[SqlDialect]) -> Result<SqlDialect, String> {
    let base = match &file.extends {
        Some(name) => Some(before.iter().find(|dialect| dialect.name == *name).ok_or_else(|| format!("{name} is not known before it"))?),
        None => None,
    };
    let shared = base.or(before.first());
    let kept = |text: &str| !file.without.iter().any(|without| without.eq_ignore_ascii_case(text));

    let mut keywords: BTreeSet<String> = shared.map(|shared| shared.keywords.iter().filter(|keyword| kept(keyword)).cloned().collect()).unwrap_or_default();
    keywords.extend(file.keywords);
    let mut combinations: Vec<Combination> = shared.map(|shared| shared.combinations.iter().filter(|found| kept(&found.text)).cloned().collect()).unwrap_or_default();
    combinations.extend(file.combinations);
    // All forms of a function that is written down here replace those from the other dialect.
    let is_here = |name: &str| file.functions.iter().any(|function| function.name == name);
    let mut functions: Vec<SqlFunction> = base.map(|base| base.functions.iter().filter(|function| kept(&function.name) && !is_here(&function.name)).cloned().collect()).unwrap_or_default();
    functions.extend(file.functions);
    functions.sort_by(|one, other| one.name.cmp(&other.name));
    Ok(SqlDialect {
        name: file.name,
        drivers: file.drivers,
        servers: file.servers,
        checker: file.checker.or(base.map(|base| base.checker)).unwrap_or_default(),
        quotes: file.rules.quotes.or(base.map(|base| base.quotes.clone())).unwrap_or_else(|| vec![Quotes::Double]),
        unquoted_names: file.rules.unquoted_names.or(base.map(|base| base.unquoted_names)).unwrap_or_default(),
        dummy_table: file.rules.dummy_table.or(base.and_then(|base| base.dummy_table.clone())),
        hash_comments: file.rules.hash_comments.or(base.map(|base| base.hash_comments)).unwrap_or_default(),
        keywords,
        combinations,
        functions,
    })
}

#[cfg(test)]
mod tests;
