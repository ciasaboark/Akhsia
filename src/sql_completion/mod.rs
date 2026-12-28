//! Suggestions for the SQL editor. This knows neither the editor nor databases: it gets the SQL and the names that are
//! known, and says what fits and which names it misses.

use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::ops::Range;
use std::sync::atomic::{AtomicBool, Ordering};

pub(crate) use fit::SqlName;
use fit::{Fit, Typed};
use scan::{Clause, Part, Place, Scan, Source, Writing};

use crate::sql_dialects::{self, Combination, Quotes, Spot, SqlDialect, SqlFunction, UnquotedNames};

mod fit;
mod scan;

/// The most tables of a query whose columns are read, and the most tables that one name is taken to mean.
const MOST_SOURCES: usize = 20;
const MOST_MEANINGS: usize = 4;
/// The most names in which typos are looked for right away.
const FEW_NAMES: usize = 2_000;
/// How many names are worth comparing in several threads, and in how many at most.
const MANY_NAMES: usize = 20_000;
const MOST_THREADS: usize = 4;

/// Describes one database schema available to SQL completion.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct SqlSchemaMetadata {
    /// Schema name as exposed by the database. Empty in databases without schemas.
    pub(crate) name: String,
    /// Tables or views contained by this schema.
    pub(crate) tables: Vec<SqlTableMetadata>,
}

/// Describes one database table or view available to SQL completion.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct SqlTableMetadata {
    /// Table or view name as exposed by the database.
    pub(crate) name: SqlName,
    /// Columns contained by this table or view, once they were read.
    pub(crate) columns: Option<Vec<SqlName>>,
}

/// Another database that the same connection can read.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct SqlDatabaseMetadata {
    pub(crate) name: String,
    /// What is in it, once that was read.
    pub(crate) schemas: Option<Vec<SqlSchemaMetadata>>,
}

/// Describes database objects available to SQL completion.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct SqlMetadata {
    /// The database that the connection is for. Empty when it has no name.
    pub(crate) database: String,
    /// Schemas visible through the selected report connection.
    pub(crate) schemas: Vec<SqlSchemaMetadata>,
    pub(crate) databases: Vec<SqlDatabaseMetadata>,
    /// What the database puts around names that need it, when it says so.
    pub(crate) quote: Option<char>,
    /// The columns of tables that were looked up as a query names them.
    pub(crate) described: HashMap<Vec<SqlWrittenName>, Vec<SqlName>>,
}

/// One part of a name as a query has it. Without quotes, the database decides about its case.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub(crate) struct SqlWrittenName {
    pub(crate) name: String,
    pub(crate) is_quoted: bool,
}

/// A table, by the names that the database gives.
#[derive(Clone, Debug, Default, Eq, Hash, PartialEq)]
pub(crate) struct SqlTableId {
    pub(crate) database: String,
    pub(crate) schema: String,
    pub(crate) name: String,
}

/// Names to read from a database.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub(crate) enum SqlNamesWanted {
    /// The tables of the connection's own database.
    Overview,
    /// Which other databases there are.
    Databases,
    /// The tables of another database.
    Database(String),
    /// The columns of a table.
    Columns(SqlTableId),
    /// The columns of a table that is not known, by the name that the query gives it.
    Described(Vec<SqlWrittenName>),
}

/// What it is, to go on with "could not be loaded".
impl fmt::Display for SqlNamesWanted {
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        let joined = |parts: &mut dyn Iterator<Item = &String>| parts.filter(|part| !part.is_empty()).cloned().collect::<Vec<_>>().join(".");
        match self {
            Self::Overview => write!(to, "table names"),
            Self::Databases => write!(to, "the list of databases"),
            Self::Database(name) => write!(to, "table names of {name}"),
            Self::Columns(table) => write!(to, "field names of {}", joined(&mut [&table.database, &table.schema, &table.name].into_iter())),
            Self::Described(name) => write!(to, "field names of {}", joined(&mut name.iter().map(|part| &part.name))),
        }
    }
}

/// What was read for one [`SqlNamesWanted`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum SqlNamesFound {
    Overview(SqlMetadata),
    Databases(Vec<String>),
    Database(Vec<SqlSchemaMetadata>),
    Columns(Vec<SqlName>),
}

impl SqlMetadata {
    /// Adds what was read. What it belongs to may be gone by now, and then it is dropped.
    pub(crate) fn add(&mut self, wanted: &SqlNamesWanted, found: SqlNamesFound) {
        match (wanted, found) {
            // What is read by itself stays.
            (_, SqlNamesFound::Overview(all)) => {
                *self = Self { databases: std::mem::take(&mut self.databases), described: std::mem::take(&mut self.described), ..all };
            }
            (_, SqlNamesFound::Databases(names)) => {
                self.databases = names.into_iter().map(|name| SqlDatabaseMetadata { name, schemas: None }).collect();
            }
            (SqlNamesWanted::Described(name), SqlNamesFound::Columns(columns)) => {
                self.described.insert(name.clone(), columns);
            }
            (SqlNamesWanted::Database(name), SqlNamesFound::Database(schemas)) => {
                if let Some(database) = self.databases.iter_mut().find(|database| database.name == *name) {
                    database.schemas = Some(schemas);
                }
            }
            (SqlNamesWanted::Columns(table), SqlNamesFound::Columns(columns)) => {
                let schemas = if table.database == self.database {
                    Some(&mut self.schemas)
                } else {
                    self.databases.iter_mut().find(|database| database.name == table.database).and_then(|database| database.schemas.as_mut())
                };
                let schema = schemas.and_then(|schemas| schemas.iter_mut().find(|schema| schema.name == table.schema));
                if let Some(table) = schema.and_then(|schema| schema.tables.iter_mut().find(|found| *found.name == *table.name)) {
                    table.columns = Some(columns);
                }
            }
            _ => {}
        }
    }

    /// The schemas that `qualifier`, which stands before a table's name, can mean, each with its database.
    fn scope(&self, qualifier: &[String]) -> Vec<(&str, &SqlSchemaMetadata)> {
        let own = |fits: &dyn Fn(&str) -> bool| self.schemas.iter().filter(|schema| fits(&schema.name)).map(|schema| (self.database.as_str(), schema)).collect::<Vec<_>>();
        match qualifier {
            [] => own(&|_| true),
            [name] => {
                let schemas = own(&|schema| same(schema, name));
                if schemas.is_empty() { self.in_database(name, "") } else { schemas }
            }
            [.., database, schema] => self.in_database(database, schema),
        }
    }

    fn in_database(&self, database: &str, schema: &str) -> Vec<(&str, &SqlSchemaMetadata)> {
        self.database(database)
            .map(|(name, schemas)| schemas.iter().filter(|found| same(&found.name, schema)).map(|found| (name, found)).collect())
            .unwrap_or_default()
    }

    /// A database whose schemas are known.
    fn database(&self, name: &str) -> Option<(&str, &[SqlSchemaMetadata])> {
        if !name.is_empty() && same(&self.database, name) {
            return Some((&self.database, &self.schemas));
        }
        let database = self.databases.iter().find(|database| same(&database.name, name))?;
        Some((&database.name, database.schemas.as_deref()?))
    }

    /// The tables that a name in a query can mean.
    fn tables_named(&self, name: &[String]) -> Vec<(SqlTableId, &SqlTableMetadata)> {
        let Some((table, qualifier)) = name.split_last() else { return Vec::new() };
        self.scope(qualifier)
            .into_iter()
            .flat_map(|(database, schema)| {
                schema.tables.iter().filter(|found| same(&found.name, table)).map(move |found| {
                    (SqlTableId { database: database.to_owned(), schema: schema.name.clone(), name: found.name.to_string() }, found)
                })
            })
            .take(MOST_MEANINGS)
            .collect()
    }

    /// The other database that `qualifier` starts with, when what is in it is not known yet.
    fn unread_database(&self, qualifier: &[String]) -> Option<&str> {
        let name = match qualifier {
            [] => return None,
            [name] if self.schemas.iter().any(|schema| same(&schema.name, name)) => return None,
            [name] | [.., name, _] => name,
        };
        self.databases.iter().find(|database| database.schemas.is_none() && same(&database.name, name)).map(|database| database.name.as_str())
    }
}

/// Identifies where one completion item came from.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) enum SqlCompletionKind {
    /// SQL keyword for the selected dialect.
    Keyword,
    /// Alias already defined in the current SQL text.
    Alias,
    /// Another database of the same connection.
    Database,
    /// Database schema name.
    Schema,
    /// Database table or view name.
    Table,
    /// Column name for a resolved table or alias.
    Column,
    /// Common table expression name.
    Cte,
    /// Function of the database.
    Function,
}

/// One SQL completion option returned by the pure completion engine.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct SqlCompletionItem {
    /// The bare name.
    pub(crate) label: String,
    /// Text inserted into the editor when this completion is accepted: with quotes where the name needs them, and with
    /// its schema where the database has several.
    pub(crate) insert_text: String,
    /// What is only shown after the name: the arguments of a function.
    pub(crate) detail: String,
    /// Completion source used by the UI for future grouping or icons.
    pub(crate) kind: SqlCompletionKind,
}

/// The SQL in the editor and what is known of the database.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SqlCompletionRequest<'a> {
    pub(crate) sql_variant: &'a str,
    pub(crate) sql_text: &'a str,
    /// In characters.
    pub(crate) cursor: usize,
    pub(crate) metadata: Option<&'a SqlMetadata>,
    /// The schema that stands for `??schema??`.
    pub(crate) selected_schema: Option<&'a str>,
}

/// What to offer at the cursor.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct SqlCompletion {
    /// Those that fit best come first.
    pub(crate) items: Vec<SqlCompletionItem>,
    /// Whether the first is close enough to what is written to be chosen by itself.
    pub(crate) is_close: bool,
    /// Whether enough is written to offer them without being asked: two characters, or a name and a dot.
    pub(crate) is_begun: bool,
    /// The characters that the chosen one replaces.
    pub(crate) replace: Range<usize>,
    /// Whether there are too many names to look for typos in right away. [`SqlCompletionRequest::complete_with_typos`]
    /// does it.
    pub(crate) is_partial: bool,
}

/// An item, and how well it fits.
type Found = (Fit, SqlCompletionItem);

/// The function whose arguments are being written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SqlCall {
    /// Where its name starts, in characters.
    pub(crate) at: usize,
    /// The function with its arguments in pieces, and whether each is the argument at the cursor.
    pub(crate) pieces: Vec<(String, bool)>,
}

impl SqlCompletionRequest<'_> {
    fn dialect(&self) -> &'static SqlDialect {
        sql_dialects::named(self.sql_variant)
    }

    /// The function that the cursor is in the brackets of, when its arguments are known.
    pub(crate) fn call(&self) -> Option<SqlCall> {
        let call = self.scan().call?;
        let forms = || self.dialect().functions.iter().filter(|function| function.brackets && function.name.eq_ignore_ascii_case(&call.name));
        // Of the forms that take this many arguments, the one that has the words between them.
        let fitting = forms().filter_map(|form| Some((form, current_argument(form, &call.separators)?)));
        let fitting = fitting.min_by_key(|(_, (_, unknown))| *unknown).map(|(form, (current, _))| (form, Some(current)));
        let (form, current) = fitting.or_else(|| forms().find(|form| form.args.is_some()).map(|form| (form, None)))?;
        let mut pieces = vec![(format!("{}(", call.name), false)];
        pieces.extend(argument_pieces(form, current));
        pieces.push((String::from(")"), false));
        Some(SqlCall { at: self.sql_text[..call.at].chars().count(), pieces })
    }

    fn scan(&self) -> Scan {
        let cursor = self.sql_text.char_indices().nth(self.cursor).map_or(self.sql_text.len(), |(at, _)| at);
        let dialect = self.dialect();
        let writing = Writing { double_quotes_are_text: !dialect.quotes.contains(&Quotes::Double), hash_comments: dialect.hash_comments };
        scan::scan(self.sql_text, cursor, writing)
    }

    /// `name` with the selected schema filled in. Without one, any schema can be meant.
    fn names(&self, name: &[Part]) -> Vec<String> {
        name.iter()
            .flat_map(|part| match part {
                Part::Name(name, _) => vec![name.clone()],
                Part::SelectedSchema => self.selected_schema.map(|schema| schema.split('.').map(str::to_owned).collect()).unwrap_or_default(),
            })
            .collect()
    }

    /// The table of `source` as the database is to be asked for it. Nothing while the schema is not chosen.
    fn written(&self, source: &Source) -> Option<Vec<SqlWrittenName>> {
        let mut parts = Vec::new();
        for part in &source.name {
            match part {
                Part::Name(name, is_quoted) => parts.push(SqlWrittenName { name: name.clone(), is_quoted: *is_quoted }),
                Part::SelectedSchema => parts.extend(self.selected_schema?.split('.').map(|name| {
                    let is_quoted = !name.chars().all(scan::is_word_char);
                    SqlWrittenName { name: name.to_owned(), is_quoted }
                })),
            }
        }
        (!parts.is_empty() && parts.iter().all(|part| !part.name.is_empty())).then_some(parts)
    }

    /// Returns completion items for one SQL editor cursor position.
    pub(crate) fn complete(&self) -> SqlCompletion {
        self.search(None)
    }

    /// The same with names that have typos in them, however many there are. Can take long, and ends early once `stop` is
    /// set, when the result is of no use.
    pub(crate) fn complete_with_typos(&self, stop: &AtomicBool) -> SqlCompletion {
        self.search(Some(stop))
    }

    fn search(&self, stop: Option<&AtomicBool>) -> SqlCompletion {
        let scan = self.scan();
        let characters = |at: usize| self.sql_text[..at].chars().count();
        let writer = Writer::new(self, &scan, stop);
        let mut found = self.items(&scan, &writer);
        // A word with a typo is only a guess, and of no use beside one that was meant as it is written.
        let is_word = |item: &SqlCompletionItem| matches!(item.kind, SqlCompletionKind::Keyword | SqlCompletionKind::Function);
        if found.iter().any(|(fit, item)| is_word(item) && *fit <= Fit::Words) {
            found.retain(|(fit, item)| !is_word(item) || !matches!(fit, Fit::Typos(_)));
        }
        found.sort_by_key(|(fit, _)| *fit);
        let mut seen = HashSet::new();
        found.retain(|(_, item)| {
            // Some databases tell tables apart by case alone.
            let name = if item.kind == SqlCompletionKind::Table { item.insert_text.clone() } else { item.insert_text.to_lowercase() };
            seen.insert((item.kind, name))
        });
        SqlCompletion {
            is_close: found.first().is_some_and(|(fit, _)| fit.is_close()),
            items: found.into_iter().map(|(_, item)| item).collect(),
            is_begun: !scan.qualifier.is_empty() || scan.prefix.chars().count() >= 2,
            replace: characters(scan.replace.start)..characters(scan.replace.end),
            is_partial: writer.is_partial.get(),
        }
    }

    /// The names that are not known yet and that this SQL has a use for.
    pub(crate) fn names_needed(&self) -> Vec<SqlNamesWanted> {
        let nothing = SqlMetadata::default();
        let metadata = self.metadata.unwrap_or(&nothing);
        let scan = self.scan();
        let mut needed = Vec::new();
        let mut add = |wanted| {
            if !needed.contains(&wanted) {
                needed.push(wanted);
            }
        };
        if source_at(&scan).is_none() && !scan.qualifier.is_empty() {
            let qualifier = self.names(&scan.qualifier);
            if let Some(database) = metadata.unread_database(&qualifier) {
                add(SqlNamesWanted::Database(database.to_owned()));
            } else if scan.place == Place::Table && metadata.scope(&qualifier).is_empty() && qualifier.first().is_some_and(|name| metadata.database(name).is_none()) {
                add(SqlNamesWanted::Databases);
            }
        }
        if scan.sources.is_empty() && scan.place == Place::Expression && !scan.qualifier.is_empty() {
            for (id, _) in metadata.tables_named(&self.names(&scan.qualifier)).into_iter().filter(|(_, table)| table.columns.is_none()) {
                add(SqlNamesWanted::Columns(id));
            }
        }
        // The one at the cursor comes first.
        let at_cursor = source_at(&scan);
        let others = scan.sources.iter().filter(|source| at_cursor.is_none_or(|at_cursor| !std::ptr::eq(at_cursor, *source)));
        for source in at_cursor.into_iter().chain(others).filter(|source| !is_cte(source, &scan)).take(MOST_SOURCES) {
            let written = self.written(source);
            if written.as_ref().is_some_and(|written| metadata.described.contains_key(written)) {
                continue;
            }
            let known = metadata.tables_named(&self.names(&source.name));
            // While a table's name is being written, it is not one yet.
            if known.is_empty() && scan.place == Place::Expression && let Some(written) = written {
                add(SqlNamesWanted::Described(written));
            }
            for (id, table) in known {
                if table.columns.is_none() {
                    add(SqlNamesWanted::Columns(id));
                }
            }
        }
        needed
    }

    fn items(&self, scan: &Scan, writer: &Writer) -> Vec<Found> {
        let keywords = |extra: &[&str]| if scan.in_quotes { Vec::new() } else { self.keywords(scan, extra) };
        if scan.place == Place::Text {
            return Vec::new();
        }
        if !scan.qualifier.is_empty() {
            let Some(metadata) = self.metadata else { return Vec::new() };
            return match source_at(scan) {
                Some(source) => self.columns(metadata, source, scan, writer),
                None => {
                    let qualifier = self.names(&scan.qualifier);
                    let mut items = members(metadata, &qualifier, writer);
                    // The table may be written before it is said that the query reads from it.
                    if scan.sources.is_empty() && scan.place == Place::Expression {
                        let columns = metadata.tables_named(&qualifier).into_iter().filter_map(|(_, table)| table.columns.as_ref()).flatten();
                        items.extend(writer.items(columns, SqlCompletionKind::Column));
                    }
                    items
                }
            };
        }
        let mut items = Vec::new();
        match scan.place {
            Place::Text => {}
            // No other names, as accepting one would usually create a duplicate or confusing alias.
            Place::Alias => items.extend(keywords(&["AS"])),
            Place::Table => {
                items.extend(scan.ctes.iter().filter_map(|cte| writer.given(cte, SqlCompletionKind::Cte)));
                if let Some(metadata) = self.metadata {
                    items.extend(schema_names(&metadata.schemas, writer));
                    items.extend(all_tables(metadata, writer));
                    items.extend(database_names(metadata, writer));
                }
                let dummy = self.dialect().dummy_table.as_ref().filter(|_| !scan.in_quotes);
                if let Some((dummy, fit)) = dummy.and_then(|dummy| Some((dummy, writer.fit(dummy)?))) {
                    let insert_text = apply_completion_keyword_case(dummy, &scan.prefix);
                    items.push((fit, SqlCompletionItem { label: dummy.clone(), insert_text, detail: String::new(), kind: SqlCompletionKind::Table }));
                }
                items.extend(keywords(&["SELECT", "WITH"]));
            }
            Place::Expression => {
                for source in &scan.sources {
                    let kind = if source.alias.is_some() { SqlCompletionKind::Alias } else { SqlCompletionKind::Table };
                    items.extend(source.qualifier().and_then(|qualifier| writer.given(qualifier, kind)));
                }
                if let Some(metadata) = self.metadata {
                    for source in &scan.sources {
                        items.extend(self.columns(metadata, source, scan, writer));
                    }
                    if scan.sources.is_empty() && scan.position.clause == Clause::Select && !scan.position.after_value {
                        let tables = metadata.schemas.iter().flat_map(|schema| &schema.tables).map(|table| &table.name);
                        items.extend(writer.items(tables, SqlCompletionKind::Table));
                    }
                    items.extend(schema_names(&metadata.schemas, writer));
                }
                items.extend(self.functions(scan, writer));
                items.extend(keywords(&[]));
            }
        }
        items
    }

    /// Whether a function can be written at the cursor.
    fn takes_function(scan: &Scan) -> bool {
        scan.place == Place::Expression && !scan.in_quotes && !scan.position.after_value && !matches!(scan.position.clause, Clause::Start | Clause::Limit)
    }

    fn functions(&self, scan: &Scan, writer: &Writer) -> Vec<Found> {
        if !Self::takes_function(scan) {
            return Vec::new();
        }
        let has_bracket = self.sql_text[scan.replace.end..].starts_with('(');
        // Within a name the text is found by chance, as there are hundreds.
        let item = |function: &SqlFunction| {
            let name = SqlName::from(function.name.as_str());
            let fit = writer.typed.fit(&name).filter(|fit| *fit <= Fit::Words);
            // A few letters fit too many functions.
            let fit = fit.or_else(|| writer.typed.typos_in_word(&name).filter(|_| writer.typed.can_have_typos()))?;
            let name = apply_completion_keyword_case(&function.name, &scan.prefix);
            let (open, detail) = match &function.args {
                _ if !function.brackets => ("", String::new()),
                Some(args) if args.is_empty() => ("()", String::new()),
                None => ("(", String::new()),
                Some(_) => ("(", argument_pieces(function, None).into_iter().map(|(piece, _)| piece).collect::<String>() + ")"),
            };
            // The bracket that is there already is shown with the arguments.
            let (insert_text, detail) = if has_bracket { (name, format!("{open}{detail}")) } else { (name + open, detail) };
            Some((fit, SqlCompletionItem { label: function.name.clone(), insert_text, detail, kind: SqlCompletionKind::Function }))
        };
        self.dialect().functions.iter().filter_map(item).collect()
    }

    /// The keywords that start with what is typed, also with typos, after the combinations of them that can be written at the cursor.
    fn keywords(&self, scan: &Scan, extra: &[&str]) -> Vec<Found> {
        let dialect = self.dialect();
        let typed = Typed::new(&scan.prefix);
        let combinations = dialect.combinations.iter().filter(|found| scan.position.allows(found.spot));
        let combinations = combinations.filter(|found| {
            let text = SqlName::from(found.text.as_str());
            !scan.prefix.is_empty() && (typed.fit(&text).is_some_and(|fit| fit <= Fit::Words) || typed.typos_in_word(&text).is_some())
        });
        // SELECT and UNION are more often written alone. LEFT and GROUP cannot be.
        let (later, first): (Vec<_>, Vec<_>) = combinations.partition(|found| matches!(found.spot, Spot::Query | Spot::Union));
        let as_items = |found: Vec<&Combination>| found.into_iter().map(|found| keyword_item(&found.text, &scan.prefix)).collect::<Vec<_>>();
        let mut items = as_items(first);
        let mut keywords = keyword_completions(self.sql_variant, &scan.prefix, extra);
        if Self::takes_function(scan) {
            keywords.retain(|keyword| !dialect.functions.iter().any(|function| function.name.eq_ignore_ascii_case(&keyword.label)));
        }
        items.extend(keywords);
        items.extend(as_items(later));
        let fit = |label: &SqlName| typed.fit(label).or_else(|| typed.typos_in_word(label)).unwrap_or(Fit::Inside);
        items.into_iter().map(|item| (fit(&item.label.as_str().into()), item)).collect()
    }

    fn columns(&self, metadata: &SqlMetadata, source: &Source, scan: &Scan, writer: &Writer) -> Vec<Found> {
        if is_cte(source, scan) {
            return Vec::new();
        }
        let described = self.written(source).and_then(|written| metadata.described.get(&written));
        let known = if described.is_some() { Vec::new() } else { metadata.tables_named(&self.names(&source.name)) };
        let columns = described.into_iter().chain(known.into_iter().filter_map(|(_, table)| table.columns.as_ref())).flatten();
        writer.items(columns, SqlCompletionKind::Column)
    }
}

/// Which argument comes after `separators`, and how many words in these the function does not know. Nothing when
/// `function` does not take that many arguments.
fn current_argument(function: &SqlFunction, separators: &[String]) -> Option<(usize, usize)> {
    let args = function.args.as_deref()?;
    let (mut current, mut unknown) = (0, 0);
    for separator in separators {
        if separator != "," {
            // Other words belong to the argument itself.
            let is_next = |index: &usize| args[*index].before.as_deref().and_then(|before| before.split(' ').next()) == Some(separator);
            match (current..args.len()).find(is_next) {
                Some(next) => current = next,
                None => unknown += 1,
            }
        } else if args.get(current + 1).is_some_and(|next| next.before.is_none()) {
            current += 1;
        } else if !args.get(current)?.repeats {
            return None;
        }
    }
    (current < args.len()).then_some((current, unknown))
}

/// The arguments of a function as they are shown, and which of the pieces is the `current` one.
fn argument_pieces(function: &SqlFunction, current: Option<usize>) -> Vec<(String, bool)> {
    let mut pieces = Vec::new();
    for (index, argument) in function.args.iter().flatten().enumerate() {
        if index > 0 {
            pieces.push((String::from(if argument.before.is_some() { " " } else { ", " }), false));
        }
        let is_current = current == Some(index);
        let mut text = argument.before.iter().map(|word| format!("{word} ")).collect::<String>() + &argument.name;
        if let Some(kind) = argument.kind.as_ref().filter(|_| is_current) {
            text = format!("{text}: {kind}");
        }
        if argument.repeats {
            text.push('…');
        }
        pieces.push((if argument.optional { format!("[{text}]") } else { text }, is_current));
    }
    pieces
}

/// The table that the name before the cursor's dot stands for. Where a table is to be written, it stands for none.
fn source_at(scan: &Scan) -> Option<&Source> {
    let [Part::Name(name, _)] = scan.qualifier.as_slice() else { return None };
    (scan.place != Place::Table).then(|| scan.sources.iter().find(|source| source.qualifier().is_some_and(|qualifier| same(qualifier, name)))).flatten()
}

/// Whether this reads from a query that WITH gave a name, which hides a table of the same name.
fn is_cte(source: &Source, scan: &Scan) -> bool {
    matches!(source.name.as_slice(), [Part::Name(name, _)] if scan.ctes.iter().any(|cte| same(cte, name)))
}

/// The tables and schemas in what is named before the dot.
fn members(metadata: &SqlMetadata, qualifier: &[String], writer: &Writer) -> Vec<Found> {
    let tables = metadata.scope(qualifier).into_iter().flat_map(|(_, schema)| &schema.tables).map(|table| &table.name);
    let mut items = writer.items(tables, SqlCompletionKind::Table);
    if let [name] = qualifier
        && let Some((_, schemas)) = metadata.database(name)
    {
        items.extend(schema_names(schemas, writer));
    }
    items
}

fn schema_names(schemas: &[SqlSchemaMetadata], writer: &Writer) -> Vec<Found> {
    let names: Vec<SqlName> = schemas.iter().filter(|schema| !schema.name.is_empty()).map(|schema| schema.name.as_str().into()).collect();
    writer.items(&names, SqlCompletionKind::Schema)
}

fn database_names(metadata: &SqlMetadata, writer: &Writer) -> Vec<Found> {
    let others = metadata.databases.iter().map(|database| &database.name);
    // The connection's own is only worth a name where there are others.
    let own = Some(&metadata.database).filter(|name| !name.is_empty() && !metadata.databases.is_empty());
    let names: Vec<SqlName> = others.chain(own).map(|name| name.as_str().into()).collect();
    writer.items(&names, SqlCompletionKind::Database)
}

/// All tables. Where there are several schemas they are written with theirs, as the database may look in another one.
fn all_tables(metadata: &SqlMetadata, writer: &Writer) -> Vec<Found> {
    let several = metadata.schemas.len() > 1;
    let tables = metadata.schemas.iter().flat_map(|schema| schema.tables.iter().map(move |table| (schema, &table.name)));
    writer
        .fitting(tables.collect(), |(_, name)| name)
        .into_iter()
        .map(|(fit, (schema, name))| {
            let mut item = writer.item(name, SqlCompletionKind::Table);
            if several && !schema.name.is_empty() {
                item.insert_text = format!("{}.{}", writer.write(&schema.name, false), item.insert_text);
            }
            (fit, item)
        })
        .collect()
}

/// Picks the names that fit what is typed, and writes them so that the database understands them.
struct Writer<'a> {
    typed: Typed<'a>,
    quotes: Quotes,
    /// Whether a name in this case has to be in quotes, as the database would change it.
    is_changed: fn(char) -> bool,
    in_quotes: bool,
    /// Set while typos are looked for in all names, and ends that.
    stop: Option<&'a AtomicBool>,
    /// Whether there were too many names to look for typos in.
    is_partial: Cell<bool>,
}

impl<'a> Writer<'a> {
    fn new(request: &SqlCompletionRequest, scan: &'a Scan, stop: Option<&'a AtomicBool>) -> Self {
        let dialect = request.dialect();
        let told = match request.metadata.and_then(|metadata| metadata.quote) {
            Some('"') => Some(Quotes::Double),
            Some('`') => Some(Quotes::Backtick),
            Some('[') => Some(Quotes::Brackets),
            _ => None,
        };
        Self {
            typed: Typed::new(&scan.prefix),
            quotes: told.or(dialect.quotes.first().copied()).unwrap_or(Quotes::Double),
            is_changed: match dialect.unquoted_names {
                UnquotedNames::ToLower => char::is_uppercase,
                UnquotedNames::ToUpper => char::is_lowercase,
                UnquotedNames::Unchanged => |_| false,
            },
            in_quotes: scan.in_quotes,
            stop,
            is_partial: Cell::new(false),
        }
    }

    fn fit(&self, name: &str) -> Option<Fit> {
        self.typed.fit(&name.into())
    }

    /// A name that the query itself gives, if it fits.
    fn given(&self, name: &str, kind: SqlCompletionKind) -> Option<Found> {
        let typos = || if self.typed.can_have_typos() { self.typed.typos(&name.into()) } else { None };
        Some((self.fit(name).or_else(typos)?, self.item(name, kind)))
    }

    /// Those of the database's `names` that fit.
    fn items<'n>(&self, names: impl IntoIterator<Item = &'n SqlName>, kind: SqlCompletionKind) -> Vec<Found> {
        let names: Vec<&SqlName> = names.into_iter().collect();
        self.fitting(names, |name| name).into_iter().map(|(fit, name)| (fit, self.item(name, kind))).collect()
    }

    /// Those of `all` whose name fits, also with typos unless there are too many names to do so right away.
    fn fitting<T: Copy + Send + Sync>(&self, all: Vec<T>, name: impl Fn(&T) -> &SqlName + Sync) -> Vec<(Fit, T)> {
        let with_typos = self.typed.can_have_typos() && (self.stop.is_some() || all.len() <= FEW_NAMES);
        if self.typed.can_have_typos() && !with_typos {
            self.is_partial.set(true);
        }
        let (typed, stop) = (&self.typed, self.stop);
        let find = |part: &[T]| {
            let mut found = Vec::new();
            for some in part.chunks(500) {
                if stop.is_some_and(|stop| stop.load(Ordering::Relaxed)) {
                    break;
                }
                found.extend(some.iter().filter_map(|one| {
                    let name = name(one);
                    let fit = typed.fit(name).or_else(|| if with_typos { typed.typos(name) } else { None });
                    Some((fit?, *one))
                }));
            }
            found
        };
        let threads = std::thread::available_parallelism().map_or(1, |threads| threads.get().min(MOST_THREADS));
        if all.len() < MANY_NAMES || threads == 1 {
            return find(&all);
        }
        std::thread::scope(|scope| {
            let parts: Vec<_> = all.chunks(all.len().div_ceil(threads)).map(|part| scope.spawn(|| find(part))).collect();
            parts.into_iter().flat_map(|part| part.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic))).collect()
        })
    }

    fn write(&self, name: &str, in_quotes: bool) -> String {
        let is_plain = name.starts_with(|value: char| value.is_alphabetic() || value == '_')
            && name.chars().all(|value| value.is_alphanumeric() || value == '_')
            && !name.contains(self.is_changed)
            && !RESERVED.iter().any(|word| name.eq_ignore_ascii_case(word));
        if is_plain && !in_quotes {
            return name.to_owned();
        }
        self.quotes.enclose(name)
    }

    fn item(&self, name: &str, kind: SqlCompletionKind) -> SqlCompletionItem {
        // Other names that the query itself gives are written as they are there.
        let as_is = matches!(kind, SqlCompletionKind::Alias | SqlCompletionKind::Cte) && !self.in_quotes && name.chars().all(scan::is_word_char);
        SqlCompletionItem {
            label: name.to_owned(),
            detail: String::new(),
            insert_text: if as_is { name.to_owned() } else { self.write(name, self.in_quotes) },
            kind,
        }
    }
}

/// Words that are no names unless they are in quotes.
const RESERVED: [&str; 60] = [
    "all", "and", "as", "asc", "between", "by", "case", "cast", "check", "column", "constraint", "create", "cross", "default", "delete", "desc",
    "distinct", "drop", "else", "end", "except", "exists", "false", "foreign", "from", "full", "group", "having", "in", "index", "inner",
    "insert", "intersect", "into", "is", "join", "key", "left", "like", "limit", "not", "null", "offset", "on", "or", "order", "outer",
    "primary", "references", "right", "select", "set", "table", "then", "true", "union", "user", "when", "where", "with",
];

/// Names are compared without regard to case, as most databases do.
fn same(one: &str, other: &str) -> bool {
    one.eq_ignore_ascii_case(other) || (!one.is_ascii() && one.to_lowercase() == other.to_lowercase())
}

/// Returns keyword completions using the typed prefix casing style.
pub(crate) fn keyword_completions(
    sql_variant: &str,
    prefix: &str,
    extra_keywords: &[&str],
) -> Vec<SqlCompletionItem> {
    let typed = Typed::new(prefix);
    let mut keywords = sql_dialects::named(sql_variant).keywords.clone();
    for keyword in extra_keywords {
        keywords.insert(keyword.to_ascii_uppercase());
    }

    keywords
        .into_iter()
        .filter(|keyword| fit::starts_with(keyword, prefix) || typed.typos_in_word(&keyword.as_str().into()).is_some())
        .map(|keyword| keyword_item(&keyword, prefix))
        .collect()
}

fn keyword_item(keyword: &str, prefix: &str) -> SqlCompletionItem {
    let display = apply_completion_keyword_case(keyword, prefix);
    SqlCompletionItem { label: display.clone(), insert_text: display, detail: String::new(), kind: SqlCompletionKind::Keyword }
}

/// Returns the canonical uppercase keyword seed text used by UI tests.
#[cfg(test)]
pub(crate) fn sql_keyword_seed_text(sql_variant: &str) -> String {
    sql_dialects::named(sql_variant).keywords.iter().cloned().collect::<Vec<_>>().join("\n")
}

/// Applies the user's current keyword casing preference to one completion.
pub(crate) fn apply_completion_keyword_case(keyword: &str, prefix: &str) -> String {
    if prefix
        .chars()
        .all(|value| !value.is_ascii_alphabetic() || value.is_ascii_lowercase())
    {
        return keyword.to_ascii_lowercase();
    }

    if prefix
        .chars()
        .all(|value| !value.is_ascii_alphabetic() || value.is_ascii_uppercase())
    {
        return keyword.to_ascii_uppercase();
    }

    if is_title_case_completion_prefix(prefix) {
        return format!(
            "{}{}",
            &keyword[..1].to_ascii_uppercase(),
            keyword[1..].to_ascii_lowercase()
        );
    }

    keyword.to_ascii_uppercase()
}

/// Returns whether the typed prefix looks like title-case SQL.
fn is_title_case_completion_prefix(prefix: &str) -> bool {
    let mut chars = prefix.chars().filter(|value| value.is_ascii_alphabetic());
    let Some(first_char) = chars.next() else {
        return false;
    };

    first_char.is_ascii_uppercase() && chars.all(|value| value.is_ascii_lowercase())
}

#[cfg(test)]
mod tests {
    use super::scan::{Place, scan};
    use super::*;

    /// The suggestions alone, for the many tests that look at nothing else.
    fn complete_sql(sql_variant: &str, sql_text: &str, cursor: usize, metadata: Option<&SqlMetadata>) -> Vec<SqlCompletionItem> {
        SqlCompletionRequest { sql_variant, sql_text, cursor, metadata, selected_schema: None }.complete().items
    }

    /// Builds fake database metadata so completion can be tested without a live DB.
    fn test_metadata() -> SqlMetadata {
        SqlMetadata {
            schemas: vec![
                schema("public", &[("foo", &["id", "name", "created_at"]), ("device_log", &["device_id", "timestamp", "value"])]),
                schema("audit", &[("events", &["event_id", "event_type"])]),
            ],
            ..SqlMetadata::default()
        }
    }

    fn schema(name: &str, tables: &[(&str, &[&str])]) -> SqlSchemaMetadata {
        let tables = tables.iter().map(|(name, columns)| SqlTableMetadata {
            name: (*name).into(),
            columns: Some(columns.iter().map(|column| (*column).into()).collect()),
        });
        SqlSchemaMetadata { name: name.to_owned(), tables: tables.collect() }
    }

    /// Returns labels from completion items for compact assertions.
    fn labels(items: Vec<SqlCompletionItem>) -> Vec<String> {
        items.into_iter().map(|item| item.label).collect()
    }

    /// Replaces the underscore marker with the actual cursor position.
    fn sql_with_cursor(sql: &str) -> (String, usize) {
        let cursor = sql
            .find('|')
            .or_else(|| sql.rfind('_'))
            .expect("Test SQL should include a cursor marker.");
        let mut sql_text = sql.to_string();
        sql_text.remove(cursor);
        let cursor_char_offset = sql_text[..cursor].chars().count();
        (sql_text, cursor_char_offset)
    }

    #[test]
    fn keyword_completion_stores_generic_keywords_once_in_canonical_case() {
        /*
         * The keyword completion source stores one canonical uppercase keyword
         * per SQL term. The UI applies the user's typed casing later, which
         * avoids duplicate SELECT/select rows in the popup.
         */
        let seed_text = sql_keyword_seed_text("Generic SQL");

        assert!(
            seed_text.lines().any(|keyword| keyword == "SELECT"),
            "Generic SQL completion should include uppercase SELECT."
        );
        assert!(
            !seed_text.lines().any(|keyword| keyword == "select"),
            "Generic SQL completion should not store duplicate lowercase select."
        );
    }

    #[test]
    fn keyword_completion_matches_typed_prefix_case() {
        /*
         * Users who type lowercase SQL should get lowercase completions, while
         * uppercase users should get uppercase completions. Mixed-case prefixes
         * fall back to canonical uppercase because there is no clear style to
         * infer from text like `SeL`.
         */
        let (sql_text, cursor) = sql_with_cursor("sele_");
        assert_eq!(
            labels(complete_sql("Generic SQL", &sql_text, cursor, None)),
            vec![String::from("select"), String::from("select distinct")],
            "Lowercase prefixes should produce lowercase keyword completions."
        );

        let (sql_text, cursor) = sql_with_cursor("SELE_");
        assert_eq!(
            labels(complete_sql("Generic SQL", &sql_text, cursor, None)),
            vec![String::from("SELECT"), String::from("SELECT DISTINCT")],
            "Uppercase prefixes should produce uppercase keyword completions."
        );

        let (sql_text, cursor) = sql_with_cursor("Sele_");
        assert_eq!(
            labels(complete_sql("Generic SQL", &sql_text, cursor, None)),
            vec![String::from("Select"), String::from("Select distinct")],
            "Title-case prefixes should produce title-case keyword completions."
        );

        let (sql_text, cursor) = sql_with_cursor("SeL_");
        assert_eq!(
            labels(complete_sql("Generic SQL", &sql_text, cursor, None)),
            vec![String::from("SELECT"), String::from("SELECT DISTINCT")],
            "Mixed-case prefixes should fall back to uppercase keyword completions."
        );
    }

    #[test]
    fn keyword_completion_adds_selected_variant_keywords() {
        /*
         * Dialect-specific completions should follow the selected SQL variant.
         * This catches accidental regressions where all variants only expose
         * the generic SQL keyword list.
         */
        let snowflake_seed_text = sql_keyword_seed_text("Snowflake");
        let sqlite_seed_text = sql_keyword_seed_text("SQLite");

        assert!(
            snowflake_seed_text
                .lines()
                .any(|keyword| keyword == "QUALIFY"),
            "Snowflake completion should include QUALIFY."
        );
        assert!(
            sqlite_seed_text.lines().any(|keyword| keyword == "PRAGMA"),
            "SQLite completion should include PRAGMA."
        );
        assert!(
            !sqlite_seed_text.lines().any(|keyword| keyword == "QUALIFY"),
            "SQLite completion should not include Snowflake-only QUALIFY."
        );
    }

    #[test]
    fn expression_context_offers_alias_not_source_table() {
        /*
         * Once a table has an alias, expression completions should guide users
         * toward the alias. The original table name is only valid in contexts
         * where a new table source can be typed.
         */
        let metadata = test_metadata();
        let (sql_text, cursor) = sql_with_cursor("select b_ from foo as bar");
        let completions = complete_sql("Generic SQL", &sql_text, cursor, Some(&metadata));

        assert!(
            completions
                .iter()
                .any(|item| item.label == "bar" && matches!(item.kind, SqlCompletionKind::Alias)),
            "Expression completion should include alias `bar`."
        );
        assert!(
            !completions.iter().any(|item| item.label == "foo"),
            "Expression completion should not include source table `foo` once alias `bar` exists."
        );
    }

    #[test]
    fn expression_context_offers_unaliased_table_as_implicit_qualifier() {
        /*
         * SQL allows an unaliased table name to be used as a qualifier. Once a
         * source has an alias we suppress the table name, but without an alias
         * the table itself should be available in expression completions.
         */
        let metadata = test_metadata();
        let (sql_text, cursor) = sql_with_cursor("select de| from device_log");
        let completions = complete_sql("Generic SQL", &sql_text, cursor, Some(&metadata));

        assert!(
            completions
                .iter()
                .any(|item| item.label == "device_log"
                    && matches!(item.kind, SqlCompletionKind::Table)),
            "Expression completion should include unaliased table `device_log` as a qualifier."
        );
    }

    #[test]
    fn expression_context_offers_fields_from_visible_unaliased_source() {
        /*
         * When a SELECT reads from a visible source, direct field names are
         * useful completions. This especially helps simple single-table reports
         * where qualifying every column would be unnecessary noise.
         */
        let metadata = test_metadata();
        let (sql_text, cursor) = sql_with_cursor("select dev| from device_log");
        let completions = complete_sql("Generic SQL", &sql_text, cursor, Some(&metadata));

        assert!(
            completions
                .iter()
                .any(|item| item.label == "device_id"
                    && matches!(item.kind, SqlCompletionKind::Column)),
            "Expression completion should include fields from visible table `device_log`."
        );
    }

    #[test]
    fn table_source_context_offers_tables_not_aliases() {
        /*
         * While typing a JOIN target, table names are valid and previously
         * defined aliases are not. This keeps later metadata completion from
         * suggesting `bar` in `left join f_`.
         */
        let metadata = test_metadata();
        let (sql_text, cursor) = sql_with_cursor("select bar.field from foo as bar left join f_");
        let completions = complete_sql("Generic SQL", &sql_text, cursor, Some(&metadata));

        assert!(
            completions
                .iter()
                .any(|item| item.label == "foo" && matches!(item.kind, SqlCompletionKind::Table)),
            "Table-source completion should include table `foo`."
        );
        assert!(
            !completions.iter().any(|item| item.label == "bar"),
            "Table-source completion should not include expression alias `bar`."
        );
    }

    #[test]
    fn schema_qualified_table_source_context_offers_schema_tables() {
        /*
         * If the user has already typed a schema qualifier, only tables inside
         * that schema should be offered after the dot.
         */
        let metadata = test_metadata();
        let (sql_text, cursor) = sql_with_cursor("select * from public.d_");
        let completions = complete_sql("Generic SQL", &sql_text, cursor, Some(&metadata));

        assert_eq!(
            labels(completions),
            vec![String::from("device_log")],
            "Schema-qualified table completion should offer matching tables in that schema."
        );
    }

    #[test]
    fn qualified_alias_context_offers_columns_for_resolved_table() {
        /*
         * Alias-qualified completion should resolve the alias back to its table
         * so `bar.` can show columns from `foo`.
         */
        let metadata = test_metadata();
        let (sql_text, cursor) = sql_with_cursor("select bar._ from public.foo as bar");
        let completions = complete_sql("Generic SQL", &sql_text, cursor, Some(&metadata));

        assert_eq!(
            labels(completions),
            vec![
                "id".to_string(),
                "name".to_string(),
                "created_at".to_string()
            ],
            "Alias-qualified completion should offer the aliased table columns."
        );
    }

    #[test]
    fn qualified_unaliased_table_context_offers_columns_for_that_table() {
        /*
         * For unaliased sources the table name itself is the effective
         * qualifier, so typing `device_log.` should immediately show the fields
         * from that table.
         */
        let metadata = test_metadata();
        let (sql_text, cursor) = sql_with_cursor("select device_log.| from device_log");
        let completions = complete_sql("Generic SQL", &sql_text, cursor, Some(&metadata));

        assert_eq!(
            labels(completions),
            vec![
                "device_id".to_string(),
                "timestamp".to_string(),
                "value".to_string()
            ],
            "Table-qualified completion should offer columns for the unaliased source."
        );
    }

    #[test]
    fn unknown_qualified_alias_context_returns_no_columns() {
        /*
         * Unknown qualifiers should not guess columns from every table. That
         * would produce noisy and misleading suggestions.
         */
        let metadata = test_metadata();
        let (sql_text, cursor) = sql_with_cursor("select missing._ from public.foo as bar");
        let completions = complete_sql("Generic SQL", &sql_text, cursor, Some(&metadata));

        assert!(
            completions.is_empty(),
            "Unknown alias completion should not return unrelated columns."
        );
    }

    #[test]
    fn cte_names_are_available_in_table_source_context() {
        /*
         * CTEs behave like local table sources. They should appear where a
         * table name is valid, such as after FROM.
         */
        let (sql_text, cursor) =
            sql_with_cursor("with recent as (select * from foo) select * from r_");
        let completions = complete_sql("Generic SQL", &sql_text, cursor, None);

        assert!(
            completions
                .iter()
                .any(|item| item.label == "recent" && matches!(item.kind, SqlCompletionKind::Cte)),
            "Table-source completion should include local CTE `recent`."
        );
    }

    #[test]
    fn alias_definition_context_does_not_offer_existing_aliases() {
        /*
         * After `AS`, the user is defining a new alias. Suggesting existing
         * aliases would encourage duplicate aliases and invalid SQL.
         */
        let metadata = test_metadata();
        let (sql_text, cursor) = sql_with_cursor("select * from foo as b_");
        let completions = complete_sql("Generic SQL", &sql_text, cursor, Some(&metadata));

        assert!(
            !completions.iter().any(|item| item.label == "bar"),
            "Alias-definition completion should not offer existing aliases."
        );
    }

    #[test]
    fn the_place_of_the_cursor_is_found_in_unfinished_sql() {
        for (sql, expected) in [
            ("|", Place::Expression),
            ("select b| from foo as bar", Place::Expression),
            ("select * from f|", Place::Table),
            ("select * from foo, f|", Place::Table),
            ("select * from foo a, (select 1) b, f|", Place::Table),
            ("select * from foo left join |", Place::Table),
            ("select a, b| from foo", Place::Expression),
            ("select * from foo where a in (1, b|", Place::Expression),
            ("select * from foo where a in (select b from c|", Place::Table),
            ("select * from (|", Place::Table),
            ("select count(|", Place::Expression),
            ("select * from foo as b|", Place::Alias),
            ("select * from foo b|", Place::Alias),
            ("select * from sales.foo b|", Place::Alias),
            ("select * from foo b w|", Place::Expression),
            ("select 1 from foo; select b|", Place::Expression),
            ("update f|", Place::Table),
            ("select * from foo where a = 'from |", Place::Text),
            ("select 1 -- from |", Place::Text),
            ("select 'it''s' /* from */ from f|", Place::Table),
        ] {
            let cursor = sql.find('|').unwrap();
            assert_eq!(scan(&sql.replace('|', ""), cursor, Writing::default()).place, expected, "{sql}");
        }
    }

    /// Each source as `name.with.dots alias`.
    fn sources(sql: &str) -> Vec<String> {
        let text = |part: &Part| match part {
            Part::Name(name, _) => name.clone(),
            Part::SelectedSchema => String::from("*"),
        };
        let found = scan(sql, 0, Writing::default()).sources;
        found.iter().map(|source| format!("{} {}", source.name.iter().map(text).collect::<Vec<_>>().join("."), source.alias.as_deref().unwrap_or("-"))).collect()
    }

    #[test]
    fn the_tables_of_a_query_are_found_however_they_are_written() {
        assert_eq!(sources("select * from public.foo as f join audit.events e on e.event_id = f.id"), ["public.foo f", "audit.events e"]);
        assert_eq!(sources("select * from a, b x, c where 1 = 1"), ["a -", "b x", "c -"]);
        assert_eq!(sources("select * from ??schema??.orders o"), ["*.orders o"]);
        assert_eq!(sources("select * from db.sales.\"Order \"\"Items\"\"\" i, `x y`, [a b].[c d]"), ["db.sales.Order \"Items\" i", "x y -", "a b.c d -"]);
        assert_eq!(sources("select * from (select id from inside) t, after"), [" t", "after -", "inside -"]);
        assert_eq!(sources("select a[1] from numbers(1, 2) n -- from no\n join last"), [" n", "last -"]);
        assert_eq!(sources("select * from sales. where a = 1"), Vec::<String>::new());
        assert_eq!(sources("select 1 from first; select 2 from second"), ["first -"]);
    }

    /// What is inserted where `|` is, and the SQL after the first suggestion is chosen.
    fn offered(variant: &str, sql: &str, metadata: &SqlMetadata, selected_schema: Option<&str>) -> (Vec<String>, String) {
        let cursor = sql[..sql.find('|').unwrap()].chars().count();
        let sql_text = sql.replacen('|', "", 1);
        let found = SqlCompletionRequest { sql_variant: variant, sql_text: &sql_text, cursor, metadata: Some(metadata), selected_schema }.complete();
        let first = found.items.first().map(|item| item.insert_text.clone()).unwrap_or_default();
        let characters: Vec<char> = sql_text.chars().collect();
        let (start, end) = (&characters[..found.replace.start], &characters[found.replace.end..]);
        let names = found.items.into_iter().filter(|item| item.kind != SqlCompletionKind::Keyword).map(|item| item.insert_text).collect();
        (names, start.iter().collect::<String>() + &first + &end.iter().collect::<String>())
    }

    #[test]
    fn the_schema_that_is_chosen_for_the_report_is_filled_in() {
        let metadata = test_metadata();
        let names = |sql, schema| offered("Generic SQL", sql, &metadata, schema).0;
        assert_eq!(names("select * from ??schema??.|", Some("audit")), ["events"]);
        assert_eq!(names("select * from ??schema??.|", None), ["foo", "device_log", "events"]);
        assert_eq!(names("select e.| from ??schema??.events e", Some("audit")), ["event_id", "event_type"]);
        assert_eq!(names("select events.| from ??schema??.events", None), ["event_id", "event_type"]);
    }

    #[test]
    fn names_that_need_quotes_get_them() {
        let one = |tables| SqlMetadata { schemas: vec![schema("", tables)], ..SqlMetadata::default() };
        let metadata = one(&[("Order Details", &["Unit Price", "order", "größe"]), ("a\"b", &[])]);
        let after = |variant, sql| offered(variant, sql, &metadata, None).1;
        assert_eq!(after("Generic SQL", "select * from ord|"), "select * from \"Order Details\"");
        assert_eq!(after("MySQL", "select * from ord|"), "select * from `Order Details`");
        assert_eq!(after("Generic SQL", "select * from a|"), "select * from \"a\"\"b\"");
        // With a quote that is there already, open or closed.
        assert_eq!(after("Generic SQL", "select * from \"Order D| where"), "select * from \"Order Details\" where");
        assert_eq!(after("Generic SQL", "select * from \"Order D|\" where"), "select * from \"Order Details\" where");
        assert_eq!(after("Generic SQL", "select d.\"Un| from \"Order Details\" d"), "select d.\"Unit Price\" from \"Order Details\" d");
        assert_eq!(after("Generic SQL", "select d.or| from \"Order Details\" d"), "select d.\"order\" from \"Order Details\" d");
        assert_eq!(after("Generic SQL", "select d.grö| from \"Order Details\" d"), "select d.größe from \"Order Details\" d");

        let cases = one(&[("Orders", &[]), ("items", &[]), ("LINES", &[])]);
        let names = |variant| offered(variant, "select * from |", &cases, None).0;
        assert_eq!(names("Generic SQL"), ["Orders", "items", "LINES"]);
        assert_eq!(names("PostgreSQL"), ["\"Orders\"", "items", "\"LINES\""]);
        assert_eq!(names("Snowflake"), ["\"Orders\"", "\"items\"", "LINES"]);
        let quoted = SqlMetadata { quote: Some('`'), ..metadata.clone() };
        assert_eq!(offered("Generic SQL", "select * from ord|", &quoted, None).1, "select * from `Order Details`");
    }

    #[test]
    fn every_name_is_offered() {
        let names: Vec<String> = (0..3000).map(|number| format!("t{number}")).chain(["Case".into(), "case".into()]).collect();
        let columns: Vec<&str> = names[..1200].iter().map(String::as_str).collect();
        let tables: Vec<(&str, &[&str])> = names.iter().map(|name| (name.as_str(), columns.as_slice())).collect();
        let metadata = SqlMetadata { schemas: vec![schema("main", &tables)], ..SqlMetadata::default() };
        let found = |sql| offered("Generic SQL", sql, &metadata, None).0.len();
        assert_eq!(found("select * from |"), 1 + 3002);
        assert_eq!(found("select * from t29|"), 1 + 10 + 100);
        assert_eq!(found("select t1.| from t1"), 1200);
    }

    #[test]
    fn tables_come_with_their_schema_where_there_are_several() {
        let metadata = test_metadata();
        assert_eq!(offered("Generic SQL", "select * from ev|", &metadata, None).1, "select * from audit.events");
        assert_eq!(offered("Generic SQL", "select * from audit.ev|", &metadata, None).1, "select * from audit.events");
        let one = SqlMetadata { schemas: vec![schema("main", &[("events", &[])])], ..SqlMetadata::default() };
        assert_eq!(offered("Generic SQL", "select * from ev|", &one, None).1, "select * from events");
    }

    #[test]
    fn other_databases_are_read_when_they_are_named() {
        let mut metadata = SqlMetadata {
            database: String::from("shop"),
            databases: vec![SqlDatabaseMetadata { name: String::from("archive"), schemas: None }],
            ..test_metadata()
        };
        let needed = |metadata: &SqlMetadata, sql: &str| {
            SqlCompletionRequest { sql_variant: "Generic SQL", sql_text: sql, cursor: sql.chars().count(), metadata: Some(metadata), selected_schema: None }.names_needed()
        };
        assert_eq!(offered("Generic SQL", "select * from arc|", &metadata, None).0, ["archive"]);
        assert_eq!(offered("Generic SQL", "select * from shop.|", &metadata, None).0, ["public", "audit"]);
        assert_eq!(offered("Generic SQL", "select * from shop.audit.|", &metadata, None).0, ["events"]);
        let read = SqlNamesWanted::Database(String::from("archive"));
        assert_eq!(needed(&metadata, "select * from archive."), [read.clone()]);
        // Fields do not wait for the tables of the whole database.
        let of = |name: &[&str]| SqlNamesWanted::Described(name.iter().map(|name| SqlWrittenName { name: (*name).into(), is_quoted: false }).collect());
        assert_eq!(needed(&metadata, "select * from Archive.old.orders o where o."), [of(&["Archive", "old", "orders"])]);

        let mut old = schema("old", &[("orders", &[])]);
        old.tables[0].columns = None;
        metadata.add(&read, SqlNamesFound::Database(vec![old]));
        assert_eq!(needed(&metadata, "select * from archive."), []);
        assert_eq!(offered("Generic SQL", "select * from archive.|", &metadata, None).0, ["old"]);
        assert_eq!(offered("Generic SQL", "select * from archive.old.|", &metadata, None).0, ["orders"]);
        let columns = needed(&metadata, "select * from Archive.old.Orders o where o.");
        assert_eq!(columns, [SqlNamesWanted::Columns(SqlTableId { database: "archive".into(), schema: "old".into(), name: "orders".into() })]);
        metadata.add(&columns[0], SqlNamesFound::Columns(vec!["total".into()]));
        assert_eq!(offered("Generic SQL", "select * from archive.old.orders o where o.|", &metadata, None).0, ["total"]);
        assert_eq!(needed(&metadata, "select * from archive.old.orders o where o."), []);
    }

    #[test]
    fn a_database_without_schemas_is_named_directly_before_its_tables() {
        let metadata = SqlMetadata { database: String::from("shop"), schemas: vec![schema("", &[("orders", &["id"])])], ..SqlMetadata::default() };
        assert_eq!(offered("MySQL", "select * from shop.|", &metadata, None).0, ["orders"]);
        assert_eq!(offered("MySQL", "select o.| from shop.orders o", &metadata, None).0, ["id"]);
        assert_eq!(offered("MySQL", "select * from |", &metadata, None).0, ["orders"]);
    }

    #[test]
    fn only_columns_of_tables_in_the_query_are_needed() {
        let mut metadata = test_metadata();
        for table in metadata.schemas.iter_mut().flat_map(|schema| &mut schema.tables) {
            table.columns = None;
        }
        let needed = |sql: &str| {
            let request = SqlCompletionRequest { sql_variant: "Generic SQL", sql_text: sql, cursor: 0, metadata: Some(&metadata), selected_schema: Some("audit") };
            let name = |wanted: SqlNamesWanted| match wanted {
                SqlNamesWanted::Columns(table) => format!("{}.{}", table.schema, table.name),
                other => other.to_string(),
            };
            request.names_needed().into_iter().map(name).collect::<Vec<_>>()
        };
        assert_eq!(needed("select 1"), Vec::<String>::new());
        assert_eq!(needed("select * from foo, ??schema??.events e, foo again, unknown"), ["public.foo", "audit.events", "field names of unknown"]);
        assert_eq!(needed("with foo as (select 1) select * from foo"), Vec::<String>::new());
    }

    #[test]
    fn fields_of_tables_that_are_not_listed_are_looked_up_by_their_written_name() {
        let needed = |marked: &str, metadata: Option<&SqlMetadata>, schema: Option<&str>| {
            let cursor = marked.find('|').unwrap();
            let request = SqlCompletionRequest { sql_variant: "Generic SQL", sql_text: &marked.replace('|', ""), cursor, metadata, selected_schema: schema };
            request.names_needed()
        };
        let sql = "select table1.| from foo.\"Bar\".table1";
        let wanted = needed(sql, None, None);
        let part = |name: &str, is_quoted| SqlWrittenName { name: name.into(), is_quoted };
        assert_eq!(wanted, [SqlNamesWanted::Described(vec![part("foo", false), part("Bar", true), part("table1", false)])]);
        assert_eq!(wanted[0].to_string(), "field names of foo.Bar.table1");

        let mut metadata = SqlMetadata::default();
        metadata.add(&wanted[0], SqlNamesFound::Columns(vec!["field1".into()]));
        // Lists that come later do not take them away.
        metadata.add(&SqlNamesWanted::Databases, SqlNamesFound::Databases(vec!["foo".into()]));
        metadata.add(&SqlNamesWanted::Overview, SqlNamesFound::Overview(test_metadata()));
        assert_eq!((metadata.databases.len(), metadata.schemas.is_empty()), (1, false));
        assert_eq!(offered("Generic SQL", sql, &metadata, None).0, ["field1"]);
        assert_eq!(needed(sql, Some(&metadata), None), []);

        // Not while the name is being written, nor for what is no table.
        for sql in ["select * from foo.bar.tab|", "select * from foo.bar.table1 t|", "select * from extract(year from a.b), (select 1) s where |",
            "select extract(year from a.b), trim(both from c) where x is distinct from d and |", "select * from ??schema??.t where |"] {
            assert!(!needed(sql, None, None).iter().any(|wanted| matches!(wanted, SqlNamesWanted::Described(_))), "{sql}");
        }
        assert_eq!(needed("select | from ??schema??.t", None, Some("a.b c")), [SqlNamesWanted::Described(vec![part("a", false), part("b c", true), part("t", false)])]);
        assert_eq!(needed("select | from (select x from t) s", None, None), [SqlNamesWanted::Described(vec![part("t", false)])]);
        assert_eq!(needed("select * from nowhere.|", None, None), [SqlNamesWanted::Databases]);
    }

    #[test]
    fn names_that_fit_better_come_first() {
        let metadata = SqlMetadata {
            schemas: vec![schema("main", &[("barfoo_x", &[]), ("old_foobar", &[]), ("foo_bar", &["seller", "customer_id"]), ("foobaz", &[])])],
            ..SqlMetadata::default()
        };
        let found = |sql: &str| {
            let request = SqlCompletionRequest { sql_variant: "Generic SQL", sql_text: sql, cursor: sql.chars().count(), metadata: Some(&metadata), selected_schema: None };
            let found = request.complete();
            (found.items.into_iter().map(|item| item.insert_text).collect::<Vec<_>>(), found.is_close)
        };
        let of = |names: &[&str], is_close| (names.iter().map(|name| (*name).to_owned()).collect::<Vec<_>>(), is_close);
        assert_eq!(found("select * from foob"), of(&["foobaz", "foo_bar", "old_foobar"], true));
        assert_eq!(found("select * from foo"), of(&["foo_bar", "foobaz", "old_foobar", "barfoo_x"], true));
        // Return is not to insert something else than what is written.
        assert_eq!(found("select * from foo_bar f where f.id"), of(&["customer_id"], false));
        // A keyword comes before a name that fits worse, and has to start with the text itself.
        assert_eq!(found("select * from foo_bar where sel").0[..2], ["seller", "select"]);
        let names = found("select * from foo_bar where i").0;
        let at = |name: &str| names.iter().position(|found| found == name).unwrap();
        assert!(at("in") < at("customer_id"));
        assert!(!found("select * from foo_bar where ere").0.contains(&"where".to_owned()));
    }

    /// All suggestions at the `|` in `sql`, with what is shown after them.
    fn shown(variant: &str, sql: &str, metadata: Option<&SqlMetadata>) -> Vec<String> {
        let cursor = sql[..sql.find('|').unwrap()].chars().count();
        let found = SqlCompletionRequest { sql_variant: variant, sql_text: &sql.replacen('|', "", 1), cursor, metadata, selected_schema: None }.complete();
        found.items.into_iter().map(|item| item.insert_text + &item.detail).collect()
    }

    #[test]
    fn keywords_that_belong_together_are_offered_where_they_fit() {
        let of = |sql: &str| shown("Generic SQL", sql, None);
        assert_eq!(of("select * from a lef|"), ["left join", "left outer join", "left"]);
        assert_eq!(of("SELECT * FROM a x LEF|")[0], "LEFT JOIN");
        assert_eq!(of("select * from a join b on a.x = b.x lj|"), ["left join", "left outer join"]);
        assert_eq!(of("sel|"), ["select", "select distinct"]);
        // What is there in full goes first, so that Return keeps it.
        assert_eq!(of("select * from a where x = 1 or|")[..2], ["or", "order by"]);
        let has = |sql: &str, text: &str| of(sql).iter().any(|found| found == text);
        for (sql, text) in [
            ("sel|", "select distinct"), ("select 1 from a union sel|", "select distinct"), ("select * from (sel|", "select distinct"),
            ("with a as (select 1) sel|", "select distinct"), ("select * from a gr|", "group by"), ("select * from a where x = ??p?? gr|", "group by"),
            ("select * from a where x is|", "is null"), ("select * from a where x is|", "is not null"), ("select * from a where (x no|", "not in"),
            ("select * from a where no|", "not exists"), ("select * from a having count(*) is|", "is null"), ("select case when x is|", "is not null"),
            ("select sum(x) over (par|", "partition by"), ("select sum(x) over (partition by y or|", "order by"), ("select * from a group by b un|", "union all"),
            ("select * from a where x in (select y from b gr|", "group by"),
        ] {
            assert!(has(sql, text), "{sql}: {:?}", of(sql));
        }
        for (sql, text) in [
            ("select lef|", "left join"), ("select * from lef|", "left join"), ("select * from a where lef|", "left join"), ("select * from a order by b gr|", "group by"),
            ("select * from a where x = 1 lef|", "left join"), ("select * from a where x = is|", "is null"), ("select x is|", "is null"),
            ("select * from a where x no|", "not exists"), ("select * from a where (x gr|", "group by"), ("select a sel|", "select distinct"),
            ("select extract(year from x lef|", "left join"),
        ] {
            assert!(!has(sql, text), "{sql}");
        }
        assert!(!shown("MySQL", "select * from a ful|", None).iter().any(|found| found.contains("join")));
    }

    #[test]
    fn tables_and_fields_are_offered_before_there_is_a_from() {
        let metadata = test_metadata();
        let of = |sql| offered("Generic SQL", sql, &metadata, None).0;
        assert_eq!(of("select dev|"), ["device_log"]);
        assert_eq!(of("select count(dev|"), ["device_log"]);
        assert_eq!(of("select events.|"), ["event_id", "event_type"]);
        assert_eq!(of("select audit.events.|"), ["event_id", "event_type"]);
        assert_eq!(of("select x dev|"), Vec::<String>::new());
        assert!(!of("select dev| from foo").contains(&"device_log".to_owned()));
        assert_eq!(of("select events.| from foo"), Vec::<String>::new());
        let mut unread = test_metadata();
        unread.schemas.iter_mut().flat_map(|schema| &mut schema.tables).for_each(|table| table.columns = None);
        let request = SqlCompletionRequest { sql_variant: "Generic SQL", sql_text: "select events.", cursor: 14, metadata: Some(&unread), selected_schema: None };
        assert_eq!(request.names_needed().iter().map(ToString::to_string).collect::<Vec<_>>(), ["field names of audit.events"]);
    }

    #[test]
    fn functions_are_offered_with_their_arguments() {
        let of = |sql: &str| shown("Generic SQL", sql, None);
        assert_eq!(of("select substr|"), ["substr(text, start, [length])", "substring(text, start, [length])"]);
        assert_eq!(of("select SUBSTR|(x)")[0], "SUBSTR(text, start, [length])");
        assert_eq!(of("select * from a where row_n|"), ["row_number()"]);
        assert_eq!(of("select current_d|"), ["current_date"]);
        // Written once, although these are keywords too.
        assert_eq!(of("select coun|"), ["count(value)"]);
        for sql in ["select * from substr|", "select a substr|", "select a as substr|", "select a.substr|", "select * from a limit substr|", "select \"substr|", "substr|"] {
            assert!(of(sql).is_empty(), "{sql}: {:?}", of(sql));
        }
        // The user's own names come first, unless a function has been typed in full.
        let mut metadata = test_metadata();
        metadata.schemas[0].tables[0].name = "substrates".into();
        assert_eq!(shown("Generic SQL", "select subs|", Some(&metadata))[0], "substrates");
    }

    /// The hint at the `|` in `sql`, with the current argument between asterisks.
    fn hint(variant: &str, sql: &str) -> Option<String> {
        let cursor = sql[..sql.find('|').unwrap()].chars().count();
        let call = SqlCompletionRequest { sql_variant: variant, sql_text: &sql.replacen('|', "", 1), cursor, metadata: None, selected_schema: None }.call()?;
        Some(call.pieces.into_iter().map(|(text, is_current)| if is_current { format!("*{text}*") } else { text }).collect())
    }

    #[test]
    fn the_argument_at_the_cursor_is_known() {
        for (sql, expected) in [
            ("select substr(|", "substr(*text: text*, start, [length])"),
            ("select substr(a, |", "substr(text, *start: integer*, [length])"),
            ("select substr(a, 1, |)", "substr(text, start, *[length: integer]*)"),
            ("select substr(upper(a, b), 'x, y', (1, 2)|", "substr(text, start, *[length: integer]*)"),
            ("select substr(a, 1, 2, |", "substr(text, start, [length])"),
            ("select substr(a, lower(|", "lower(*text: text*)"),
            ("select Substring(a from |", "Substring(text *FROM start: integer* [FOR length])"),
            ("select substring(a from 1 for |", "substring(text FROM start *[FOR length: integer]*)"),
            ("select cast(a as |", "cast(value *AS type: data type*)"),
            ("select coalesce(a, b, c, |", "coalesce(value, *replacement: any…*)"),
            ("select sum(case when a then b end|", "sum(*value: numeric*)"),
            ("select left(a, |", "left(text, *length: integer*)"),
            ("select '''é', left(|", "left(*text: text*, length)"),
        ] {
            assert_eq!(hint("Generic SQL", sql).as_deref(), Some(expected), "{sql}");
        }
        for sql in ["select substr(a)|", "select nothing(|", "select * from a left join (|", "select a in (|", "select coalesce((select |", "select substr|(", "select 'substr(|'", "-- substr(|", "select substr(a); select |"] {
            assert_eq!(hint("Generic SQL", sql), None, "{sql}");
        }
    }

    #[test]
    fn numbers_and_texts_bring_up_nothing() {
        let metadata = test_metadata();
        let begun = |sql: &str| {
            let request = SqlCompletionRequest { sql_variant: "Generic SQL", sql_text: sql, cursor: sql.chars().count(), metadata: Some(&metadata), selected_schema: None };
            let found = request.complete();
            found.is_begun && !found.items.is_empty()
        };
        assert!(begun("select fr"));
        for sql in ["select 12", "select 1.", "select 'na", "select n", "select -- na"] {
            assert!(!begun(sql), "{sql}");
        }
    }

    #[test]
    fn completion_items_include_kind_for_future_grouping() {
        /*
         * The GTK popup currently only renders labels, but keeping completion
         * kinds in the pure model lets us add icons or grouped sections later
         * without changing the completion rules.
         */
        let metadata = test_metadata();
        let (sql_text, cursor) = sql_with_cursor("select bar.i_ from foo as bar");
        let completions = complete_sql("Generic SQL", &sql_text, cursor, Some(&metadata));

        assert_eq!(
            completions.first(),
            Some(&SqlCompletionItem {
                label: "id".to_string(),
                detail: String::new(),
                insert_text: "id".to_string(),
                kind: SqlCompletionKind::Column,
            }),
            "Column completions should preserve kind metadata."
        );
    }

    #[test]
    fn names_with_typos_come_last_and_are_not_chosen() {
        let complete = |metadata: &SqlMetadata, sql: &str, stop: Option<&AtomicBool>| {
            let request = SqlCompletionRequest { sql_variant: "SQLite", sql_text: sql, cursor: sql.chars().count(), metadata: Some(metadata), selected_schema: None };
            match stop {
                Some(stop) => request.complete_with_typos(stop),
                None => request.complete(),
            }
        };
        let names = |found: &SqlCompletion| found.items.iter().filter(|item| item.kind != SqlCompletionKind::Keyword).map(|item| item.insert_text.clone()).collect::<Vec<_>>();
        let table = |name: &str| SqlTableMetadata { name: name.into(), columns: Some(vec!["ordered_on".into(), "status".into()]) };
        let of = |tables: Vec<SqlTableMetadata>| SqlMetadata { schemas: vec![SqlSchemaMetadata { name: String::from("main"), tables }], ..SqlMetadata::default() };
        let few = of(["foobar", "ordre_log", "orders", "old_orders"].map(table).into());

        let found = complete(&few, "SELECT * FROM foba", None);
        assert_eq!((names(&found), found.is_close, found.is_partial), (vec![String::from("foobar")], false, false));
        let found = complete(&few, "SELECT * FROM order", None);
        assert_eq!((names(&found), found.is_close), (["orders", "old_orders", "ordre_log"].map(String::from).to_vec(), true));
        assert_eq!(names(&complete(&few, "SELECT * FROM orders WHERE statsu", None)), ["status"]);
        assert_eq!(names(&complete(&few, "SELECT * FROM mian", None)), ["main"]);
        // Functions and keywords as well, after the names.
        assert_eq!(names(&complete(&few, "SELECT subtsr", None))[0], "substr(");
        let texts = |sql: &str| {
            let found = complete(&few, sql, None);
            (found.items.into_iter().map(|item| item.insert_text).collect::<Vec<_>>(), found.is_close)
        };
        assert_eq!(texts("SELECT * FROM orders lft"), (["left join", "left outer join", "left"].map(String::from).to_vec(), false));
        assert_eq!(texts("SELECT * FROM orders GRUOP").0[..2], ["GROUP BY", "GROUP"]);
        assert_eq!(texts("slect").0[0], "select");
        assert_eq!(texts("SELECT * FROM orders WHERE ordre").0, ["orders", "ordered_on", "order"]);

        // Many are searched only when asked, and in several threads.
        let many = of((0..MANY_NAMES + 10).map(|number| SqlTableMetadata { name: format!("table_{number}").into(), columns: None }).chain([table("foobar"), table("old_foba")]).collect());
        let found = complete(&many, "SELECT * FROM foba", None);
        assert_eq!((names(&found), found.is_partial), (vec![String::from("old_foba")], true));
        let go = AtomicBool::new(false);
        let found = complete(&many, "SELECT * FROM foba", Some(&go));
        assert_eq!((names(&found), found.is_partial), (["old_foba", "foobar"].map(String::from).to_vec(), false));
        assert!(!complete(&many, "SELECT * FROM foo", None).is_partial, "too short for typos");
        assert_eq!(names(&complete(&many, "SELECT * FROM foba", Some(&AtomicBool::new(true)))), Vec::<String>::new());
    }
}
