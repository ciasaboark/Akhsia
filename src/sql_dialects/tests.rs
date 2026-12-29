use super::*;

/// Each file by itself, for what is only wrong within one.
fn files() -> Vec<(&'static str, File)> {
    FILES.iter().map(|(name, text)| (*name, serde_json::from_str(text).unwrap_or_else(|error| panic!("{name}.json: {error}")))).collect()
}

#[test]
fn every_file_is_written_as_the_others_are() {
    let mut mistakes = Vec::new();
    let mut names = BTreeSet::new();
    for (file, found) in files() {
        let mut wrong = |what: String| mistakes.push(format!("{file}.json: {what}"));
        if !names.insert(found.name.clone()) {
            wrong(format!("{} is there twice", found.name));
        }
        if found._documentation.is_empty() {
            wrong(String::from("it does not say where it comes from"));
        }
        for part in found.drivers.iter().chain(&found.servers) {
            if part.is_empty() || *part != part.to_lowercase() {
                wrong(format!("the driver or server {part:?} is not in lower case"));
            }
        }
        let texts = found.keywords.iter().map(|keyword| (keyword, false)).chain(found.combinations.iter().map(|found| (&found.text, true)));
        let mut seen = BTreeSet::new();
        for (text, has_spaces) in texts {
            let is_fine = |word: &str| !word.is_empty() && word.chars().all(|value| value.is_ascii_uppercase() || value.is_ascii_digit() || value == '_');
            if !text.split(' ').all(is_fine) || text.contains(' ') != has_spaces {
                wrong(format!("{text:?} is not written like a keyword or combination"));
            }
            if !seen.insert(text) {
                wrong(format!("{text} is there twice"));
            }
        }
        for pair in found.functions.windows(2) {
            if pair[0].name > pair[1].name {
                wrong(format!("{} comes after {}", pair[1].name, pair[0].name));
            }
            if pair[0] == pair[1] || (pair[0].name == pair[1].name && (pair[0].args.is_none() || pair[1].args.is_none())) {
                wrong(format!("{} is there twice", pair[0].name));
            }
        }
        for function in &found.functions {
            let name = &function.name;
            if name.is_empty() || !name.chars().all(|value| value.is_ascii_uppercase() || value.is_ascii_digit() || "_$.".contains(value)) {
                wrong(format!("{name:?} is not the name of a function in capitals"));
            }
            let args = function.args.as_deref().unwrap_or_default();
            if !function.brackets && !args.is_empty() {
                wrong(format!("{name} has arguments but no brackets"));
            }
            for (index, argument) in args.iter().enumerate() {
                let is_word = |text: &str| !text.is_empty() && text.trim() == text && !text.contains(['(', ')', ',', '[', ']']);
                if !is_word(&argument.name) || argument.kind.as_deref().is_some_and(|kind| kind.trim().is_empty()) {
                    wrong(format!("an argument of {name} has no proper name or type"));
                }
                if args[..index].iter().any(|before| before.name == argument.name) {
                    wrong(format!("{name} has the argument {} twice", argument.name));
                }
                if argument.before.as_deref().is_some_and(|before| !before.split(' ').all(|word| !word.is_empty() && word.chars().all(|value| value.is_ascii_uppercase()))) {
                    wrong(format!("the word before {} of {name} is not in capitals", argument.name));
                }
            }
        }
        let own = |text: &String| found.keywords.contains(text) || found.combinations.iter().any(|found| found.text == *text) || found.functions.iter().any(|function| function.name == *text);
        for text in &found.without {
            if own(text) {
                wrong(format!("{text} is both in it and left out"));
            }
        }
    }
    assert!(mistakes.is_empty(), "{}", mistakes.join("\n"));
}

#[test]
fn what_is_left_out_would_otherwise_be_there() {
    let all = all();
    for (file, found) in files().into_iter().skip(1) {
        let shared = found.extends.as_ref().map_or(&all[0], |name| all.iter().find(|dialect| dialect.name == *name).unwrap());
        for text in &found.without {
            let has = shared.keywords.contains(text) || shared.combinations.iter().any(|found| found.text == *text) || (found.extends.is_some() && shared.functions.iter().any(|function| function.name == *text));
            assert!(has, "{file}.json leaves out {text}, which it does not get from {}", shared.name);
        }
    }
}

#[test]
fn a_dialect_builds_on_another() {
    let read = |second: &str| {
        let first = r#"{ "name": "One", "documentation": ["-"], "keywords": ["A", "B"], "rules": { "quotes": ["`"] },
            "functions": [{ "name": "F" }, { "name": "G" }, { "name": "H" }] }"#;
        read(&[("one", first), ("two", second)])
    };
    let two = &read(r#"{ "name": "Two", "extends": "One", "documentation": ["-"], "keywords": ["C"], "without": ["A", "F"],
        "functions": [{ "name": "G", "args": [] }] }"#).unwrap()[1];
    assert_eq!(two.keywords.iter().map(String::as_str).collect::<Vec<_>>(), ["B", "C"]);
    assert_eq!(two.functions.iter().map(|function| (function.name.as_str(), function.args.is_some())).collect::<Vec<_>>(), [("G", true), ("H", false)]);
    assert_eq!(two.enclose("a`b"), "`a``b`");
    // Without that it only shares the keywords.
    let two = &read(r#"{ "name": "Two", "documentation": ["-"] }"#).unwrap()[1];
    assert_eq!((two.keywords.len(), two.functions.len(), two.enclose("a]\"b")), (2, 0, String::from("\"a]\"\"b\"")));
    for wrong in [r#"{ "name": "Two" }"#, r#"{ "name": "Two", "documentation": [], "colour": 1 }"#, r#"{ "name": "Two", "documentation": [], "extends": "Three" }"#] {
        assert!(read(wrong).unwrap_err().starts_with("two.json: "), "{wrong}");
    }
    assert_eq!(Quotes::Brackets.enclose("a]; b"), "[a]]; b]");
}

#[test]
fn drivers_and_servers_tell_the_dialect() {
    let of = |driver, server| of_connection(driver, server).map(|dialect| dialect.name.as_str());
    for (driver, server, expected) in [
        ("SQLite3", "", Some("SQLite")),
        ("PostgreSQL Unicode", "", Some("PostgreSQL")),
        ("psqlODBC", "", Some("PostgreSQL")),
        ("SnowflakeDSIIDriver", "", Some("Snowflake")),
        ("MySQL ODBC 8.0 Unicode Driver", "", Some("MySQL")),
        ("MariaDB ODBC 3.1 Driver", "", Some("MariaDB")),
        ("ODBC Driver 18 for SQL Server", "db1,1433", Some("Microsoft SQL Server")),
        ("ODBC Driver 18 for SQL Server", "tcp:Sales.database.windows.net", Some("Azure SQL Database")),
        ("FreeTDS", "x.datawarehouse.fabric.microsoft.com", Some("Microsoft Fabric")),
        ("Oracle in OraClient19Home1", "", Some("Oracle Database")),
        ("Simba Spark ODBC Driver", "localhost", Some("Apache Spark SQL")),
        ("Simba Spark ODBC Driver", "adb-1.2.azuredatabricks.net", Some("Databricks")),
        ("Databricks ODBC Driver", "", Some("Databricks")),
        ("Cloudera ODBC Driver for Apache Hive", "", Some("Apache Hive")),
        ("Simba ODBC Driver for Google BigQuery", "", Some("Google BigQuery")),
        ("IBM DB2 ODBC DRIVER", "", Some("IBM Db2")),
        ("IBM INFORMIX ODBC DRIVER", "", Some("IBM Informix")),
        ("Teradata Database ODBC Driver 17.20", "", Some("Teradata")),
        ("HDBODBC", "", Some("SAP HANA")),
        ("Adaptive Server Enterprise", "", Some("SAP Adaptive Server")),
        ("Firebird/InterBase(r) driver", "", Some("Firebird")),
        ("Microsoft Access Driver (*.mdb, *.accdb)", "", Some("Microsoft Access")),
        ("FileMaker ODBC", "", Some("Claris FileMaker")),
        ("Some Driver", "", None),
    ] {
        assert_eq!(of(driver, server), expected, "{driver} {server}");
    }
    assert_eq!(named("From the future").name, GENERIC);
    assert_eq!(all()[0].name, GENERIC);
    assert_eq!((names().len(), &names()[..3]), (22, [GENERIC, "Apache Hive", "Apache Spark SQL"].as_slice()));
}

/// Queries like those in the documentation of each dialect.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Samples {
    valid: Vec<String>,
    broken: Vec<String>,
    /// Statements that change data. Safe Mode has to stop these, see `new_report_dialog.rs`.
    #[serde(rename = "changes")]
    _changes: Vec<String>,
    /// Valid queries that the checker marks although it should not.
    #[serde(default)]
    not_understood: Vec<String>,
}

#[test]
fn queries_from_the_documentation_are_understood() {
    let samples: std::collections::BTreeMap<String, Samples> = serde_json::from_str(include_str!("samples.json")).unwrap();
    let mut mistakes = Vec::new();
    for dialect in all() {
        let Some(samples) = samples.get(&dialect.name) else {
            mistakes.push(format!("{} has no samples", dialect.name));
            continue;
        };
        let check = |sql: &String| sqlparser::parser::Parser::parse_sql(dialect.checker.dialect().as_ref(), &dialect.checker.readable(sql)).err();
        assert!(!samples.valid.is_empty() && !samples.broken.is_empty() && !samples._changes.is_empty(), "{}", dialect.name);
        mistakes.extend(samples.valid.iter().filter_map(|sql| Some(format!("{}: {sql}\n  {}", dialect.name, check(sql)?))));
        let passing = samples.broken.iter().chain(&samples.not_understood).filter(|sql| check(sql).is_none());
        mistakes.extend(passing.map(|sql| format!("{}: this passes: {sql}", dialect.name)));
    }
    assert!(samples.keys().all(|name| all().iter().any(|dialect| dialect.name == *name)));
    assert!(mistakes.is_empty(), "{}", mistakes.join("\n"));
}
