//! Which tables a database has and what their columns are, whatever kind of database it is.

use crate::state::{ConnectionProfile, ConnectionType};

/// A table or view of a database, with its columns when those were asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TableStructure {
    /// The schema that it is in, for databases that have them.
    pub(crate) schema: Option<String>,
    pub(crate) name: String,
    /// `table`, `view`, or another kind that the database names.
    pub(crate) kind: String,
    /// Each column's name and type, which is empty when the database gives none.
    pub(crate) columns: Vec<(String, String)>,
}

impl TableStructure {
    /// Whether this is what `asked` names: a table, or a schema and a table with a dot between them.
    pub(crate) fn is_named(&self, asked: &str) -> bool {
        self.name.eq_ignore_ascii_case(asked)
            || self.schema.as_ref().is_some_and(|schema| format!("{schema}.{}", self.name).eq_ignore_ascii_case(asked))
    }

    pub(super) fn is_in(&self, schema: Option<&str>) -> bool {
        schema.is_none_or(|wanted| self.schema.as_ref().is_some_and(|schema| schema.eq_ignore_ascii_case(wanted)))
    }
}

/// What to read of a database.
#[derive(Clone, Debug, Default)]
pub(crate) struct Wanted {
    /// Only what is in this schema.
    pub(crate) schema: Option<String>,
    /// The tables whose columns to read. When there are none, all tables are listed without columns.
    pub(crate) tables: Vec<String>,
    /// The most tables whose columns are read at once.
    pub(crate) most: usize,
}

impl Wanted {
    /// Takes from `listed`, which is all there is, what was asked for, in a fixed order.
    pub(super) fn chosen(&self, mut listed: Vec<TableStructure>) -> Result<Vec<TableStructure>, String> {
        listed.retain(|table| table.is_in(self.schema.as_deref()));
        listed.sort_by_cached_key(|table| (table.schema.as_ref().map(|schema| schema.to_lowercase()), table.name.to_lowercase(), table.schema.clone(), table.name.clone()));
        listed.dedup_by(|one, other| one.schema == other.schema && one.name == other.name);
        if self.tables.is_empty() {
            return Ok(listed);
        }
        listed.retain(|table| self.tables.iter().any(|asked| table.is_named(asked)));
        if listed.len() > self.most {
            let mut schemas: Vec<&str> = listed.iter().filter_map(|table| table.schema.as_deref()).collect();
            schemas.dedup();
            schemas.truncate(self.most);
            return Err(format!(
                "These names fit {} tables, and at most {} can be described in one call. Give a schema, or ask for fewer tables. They are in these schemas, among others: {}.",
                listed.len(),
                self.most,
                schemas.join(", ")
            ));
        }
        Ok(listed)
    }
}

/// Reads names and types only, never rows. This blocks, for a limited time.
pub(crate) fn read(profile: &ConnectionProfile, wanted: Wanted) -> Result<Vec<TableStructure>, String> {
    match profile.connection_type {
        ConnectionType::Sqlite => super::sqlite::read_structure(profile, &wanted),
        ConnectionType::Odbc => super::odbc_structure::read(profile, wanted),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(schema: &str, name: &str) -> TableStructure {
        TableStructure { schema: (!schema.is_empty()).then(|| schema.to_owned()), name: name.to_owned(), kind: "table".into(), columns: Vec::new() }
    }

    fn chosen(schema: Option<&str>, tables: &[&str]) -> Result<Vec<String>, String> {
        let all = vec![table("sales", "orders"), table("Archive", "Orders"), table("sales", "a.b"), table("sales", "orders"), table("", "loose")];
        let wanted = Wanted { schema: schema.map(str::to_owned), tables: tables.iter().map(|name| (*name).to_owned()).collect(), most: 2 };
        Ok(wanted.chosen(all)?.into_iter().map(|table| format!("{}/{}", table.schema.unwrap_or_default(), table.name)).collect())
    }

    #[test]
    fn tables_are_found_by_name_with_or_without_their_schema() {
        assert_eq!(chosen(None, &[]).unwrap(), ["/loose", "Archive/Orders", "sales/a.b", "sales/orders"]);
        assert_eq!(chosen(Some("SALES"), &[]).unwrap(), ["sales/a.b", "sales/orders"]);
        assert_eq!(chosen(None, &["orders"]).unwrap(), ["Archive/Orders", "sales/orders"]);
        assert_eq!(chosen(None, &["archive.orders", "a.b"]).unwrap(), ["Archive/Orders", "sales/a.b"]);
        assert_eq!(chosen(Some("sales"), &["orders"]).unwrap(), ["sales/orders"]);
        assert!(chosen(None, &["gone"]).unwrap().is_empty());
        let many = chosen(None, &["orders", "loose"]).unwrap_err();
        assert!(many.contains("fit 3 tables") && many.contains("Archive"), "{many}");
    }
}
