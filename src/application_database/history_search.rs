//! Small, parameterized history search syntax; exact schedule scope stays separate.

/// Parsed search terms shared by initial history queries and older pages.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct HistorySearch {
    pub(crate) schedule_id: Option<String>,
    terms: Vec<(String, String)>,
}

impl HistorySearch {
    /// Parses whitespace-separated terms, preserving quoted phrases and rejecting typos.
    pub(crate) fn parse(text: &str, schedule_id: Option<String>) -> Result<Self, String> {
        let mut tokens = Vec::new();
        let mut token = String::new();
        let mut quoted = false;
        for character in text.chars() {
            match character {
                '"' => quoted = !quoted,
                c if c.is_whitespace() && !quoted => {
                    if !token.is_empty() { tokens.push(std::mem::take(&mut token)); }
                }
                c => token.push(c),
            }
        }
        if quoted { return Err("Close the quoted search phrase with a double quote.".into()); }
        if !token.is_empty() { tokens.push(token); }
        let mut terms = Vec::new();
        for token in tokens {
            let (field, value) = token.split_once(':').unwrap_or(("", &token));
            if !["", "name", "report", "status", "result"].contains(&field) {
                return Err(format!("Unknown search field: {field}. Use name, report, status, or result."));
            }
            if value.is_empty() { return Err(format!("Enter a value after {field}:.")); }
            terms.push((field.into(), value.into()));
        }
        Ok(Self { schedule_id, terms })
    }

    /// Uses bound substring parameters so punctuation never becomes SQL or wildcard syntax.
    pub(crate) fn conditions(&self) -> (String, Vec<sea_orm::Value>) {
        let mut sql = String::from("status <> 'queued'");
        let mut values = Vec::new();
        if let Some(id) = &self.schedule_id {
            sql.push_str(" AND job_id = ?"); values.push(id.clone().into());
        }
        for (field, value) in &self.terms {
            let columns: &[&str] = match field.as_str() {
                "name" => &["job_name"],
                "report" => &["report_title", "source_filename"],
                "status" => &["status"],
                "result" => &["result"],
                _ => &["job_name", "report_title", "source_filename", "status", "result"],
            };
            sql.push_str(" AND (");
            for (index, column) in columns.iter().enumerate() {
                if index > 0 { sql.push_str(" OR "); }
                sql.push_str(&format!("instr(lower(COALESCE({column},'')), lower(?)) > 0"));
                values.push(value.clone().into());
            }
            sql.push(')');
        }
        (sql, values)
    }
}

#[cfg(test)]
mod tests {
    /// Phrases and field scopes must survive parsing; malformed input must never broaden a search.
    #[test]
    fn parses_phrases_and_rejects_invalid_fields() {
        let search = super::HistorySearch::parse("status:failed report:\"Sales Summary\" refused", Some("id".into())).unwrap();
        assert_eq!(search.terms.len(), 3);
        assert_eq!(search.terms[1].1, "Sales Summary");
        assert!(super::HistorySearch::parse("unknown:value", None).is_err());
        assert!(super::HistorySearch::parse("\"unfinished", None).is_err());
        assert!(super::HistorySearch::parse("status:", None).is_err());
        // Search data is bound, including SQL punctuation and literal wildcard characters.
        let (sql, values) = super::HistorySearch::parse("result:\"%' OR 1=1\"", None).unwrap().conditions();
        assert!(!sql.contains("1=1"));
        assert_eq!(values.len(), 1);
    }
}
