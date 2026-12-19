//! Keeping user names, passwords and other secrets out of what is sent to the assistant's provider, and out of the
//! log. Fields that are known to be sensitive are replaced as a whole; in any other text, the parts that look like
//! credentials are replaced, and so are the secrets the application has been told of. This is an attempt and not a
//! promise: a secret written some other way, and not told of, is not recognized.

/// What every stand-in for a hidden value starts with.
pub(crate) const PREFIX: &str = "REDACTED_";
const USERNAME: &str = "REDACTED_USERNAME";
const PASSWORD: &str = "REDACTED_PASSWORD";
const TOKEN: &str = "REDACTED_TOKEN";
const KEY: &str = "REDACTED_KEY";
const SECRET: &str = "REDACTED_SECRET";

/// What stands in for the value of something named `name`, if the name says it is secret or personal.
fn kind_of(name: &str) -> Option<&'static str> {
    // A property the user added is stored under a prefix, which says nothing about what it holds.
    let name = name.rsplit(':').next().unwrap_or(name);
    let name: String = name.chars().filter(char::is_ascii_alphanumeric).map(|character| character.to_ascii_lowercase()).collect();
    let has = |parts: &[&str]| parts.iter().any(|part| name.contains(part));
    if has(&["privatekey", "apikey", "accesskey", "accountkey"]) {
        // Checked first: the password of a private key is a password.
        Some(if has(&["pwd", "password"]) { PASSWORD } else { KEY })
    } else if has(&["password", "passwd", "pwd"]) || name == "pass" {
        Some(PASSWORD)
    } else if has(&["token"]) || name == "pat" {
        Some(TOKEN)
    } else if has(&["secret", "credential", "signature"]) || name == "sig" {
        Some(SECRET)
    } else if has(&["username", "userid"]) || name == "user" || name == "uid" {
        Some(USERNAME)
    } else {
        None
    }
}

/// The stand-in for the whole value of a sensitive field.
pub(crate) fn stand_in(name: &str) -> &'static str {
    kind_of(name).unwrap_or(SECRET)
}

fn ends_a_word(character: char) -> bool {
    character.is_whitespace() || matches!(character, ';' | ',' | '=' | '"' | '\'' | '(' | ')' | '<' | '>' | '?' | '&' | '#')
}

/// Replaces what stands before an `@`: `user:password@host`, in a URL or on its own, and `user/password@host`.
fn hide_user_info(text: &str) -> String {
    let mut hidden = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('@') {
        let before = &rest[..at];
        let word = before.rfind(ends_a_word).map_or(0, |index| index + before[index..].chars().next().map_or(1, char::len_utf8));
        // In a URL everything between the `//` and the `@` belongs to the user, slashes in a password included.
        let url = before[word..].find("//").map(|index| word + index + 2);
        let start = url.unwrap_or_else(|| {
            let slash = before[word..].rfind('/').map(|index| word + index);
            match slash {
                // `user/password@host`
                Some(slash) => before[word..slash].rfind([':', '/']).map_or(word, |index| word + index + 1),
                None => word,
            }
        });
        let info = &before[start..];
        hidden.push_str(&before[..start]);
        if info.is_empty() || info.starts_with(PREFIX) {
            hidden.push_str(info);
        } else if let Some((_, _)) = info.split_once([':', '/']) {
            let separator = info.chars().find(|character| matches!(character, ':' | '/')).unwrap_or(':');
            hidden.push_str(USERNAME);
            hidden.push(separator);
            hidden.push_str(PASSWORD);
        } else {
            hidden.push_str(USERNAME);
        }
        hidden.push('@');
        rest = &rest[at + 1..];
    }
    hidden.push_str(rest);
    hidden
}

/// Replaces the values of `name=value` pairs whose name says they are secret, in connection strings, URL queries and
/// the like.
fn hide_pairs(text: &str) -> String {
    // Where pairs are separated by semicolons, a value may have spaces in it.
    let semicolons = text.contains(';');
    let mut hidden = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(equals) = rest.find('=') {
        let before = &rest[..equals];
        let trimmed = before.trim_end();
        let is_name = |character: char| character.is_ascii_alphanumeric() || matches!(character, '_' | '-' | '.' | ':');
        let mut start = trimmed.rfind(|character| !is_name(character)).map_or(0, |index| index + trimmed[index..].chars().next().map_or(1, char::len_utf8));
        // "User ID" is written with a space.
        if trimmed[start..].eq_ignore_ascii_case("id") && trimmed[..start].trim_end().to_ascii_lowercase().ends_with("user") {
            start = trimmed[..start].trim_end().len() - 4;
        }
        let kind = kind_of(&trimmed[start..]);
        let after = &rest[equals + 1..];
        let value = after.trim_start();
        let lead = after.len() - value.len();
        let end = match value.chars().next() {
            Some('{') => value.find('}').map_or(value.len(), |index| index + 1),
            Some(quote @ ('"' | '\'')) => value[1..].find(quote).map_or(value.len(), |index| index + 2),
            _ => value.find(|character: char| matches!(character, ';' | '&' | '\n') || (!semicolons && character.is_whitespace())).unwrap_or(value.len()),
        };
        hidden.push_str(&rest[..=equals]);
        match kind {
            Some(kind) if end > 0 && !value.starts_with(PREFIX) => {
                hidden.push_str(&after[..lead]);
                hidden.push_str(kind);
                rest = &value[end..];
            }
            _ => rest = after,
        }
    }
    hidden.push_str(rest);
    hidden
}

/// `text` with the parts that look like credentials replaced.
pub(crate) fn redact(text: &str) -> String {
    hide_pairs(&hide_user_info(text))
}

/// The secrets the application holds, longest first, so that one that holds another is replaced whole.
static KNOWN: std::sync::RwLock<Vec<String>> = std::sync::RwLock::new(Vec::new());

/// The shortest value taken as a secret to look for. A shorter one would replace parts of ordinary words.
const SHORTEST_KNOWN: usize = 4;

/// Tells the log of a secret the application holds, such as a connection's password or an assistant's key, so that it
/// is replaced wherever it turns up in a line, whatever surrounds it.
pub(crate) fn remember(value: &str) {
    let value = value.trim();
    if value.chars().count() < SHORTEST_KNOWN {
        return;
    }
    let Ok(mut known) = KNOWN.write() else { return };
    if !known.iter().any(|held| held == value) {
        known.push(value.to_owned());
        known.sort_by_key(|held| std::cmp::Reverse(held.len()));
    }
}

/// `text` with every secret the application was told of replaced.
fn hide_known(text: &str) -> String {
    let Ok(known) = KNOWN.read() else { return text.to_owned() };
    let mut hidden = text.to_owned();
    for value in known.iter() {
        if hidden.contains(value.as_str()) {
            hidden = hidden.replace(value.as_str(), SECRET);
        }
    }
    hidden
}

/// The names the user gave things, such as connections and reports, longest first. The log keeps them, as it stays on
/// the user's computer; what is sent away does not.
static NAMES: std::sync::RwLock<Vec<String>> = std::sync::RwLock::new(Vec::new());

/// What stands in for a name the user gave something.
const NAME: &str = "REDACTED_NAME";

/// What stands in for the path of a file or folder.
const PATH: &str = "<path>";

/// Tells what is sent away of a name the user gave something, such as a connection or a report, so that it is left out.
pub(crate) fn remember_name(name: &str) {
    let name = name.trim();
    if name.chars().count() < SHORTEST_KNOWN {
        return;
    }
    let Ok(mut names) = NAMES.write() else { return };
    if !names.iter().any(|held| held == name) {
        names.push(name.to_owned());
        names.sort_by_key(|held| std::cmp::Reverse(held.len()));
    }
}

/// Replaces whole paths of files and folders: `C:\…`, `\\server\…`, `~/…` and `/…` of two parts or more. What stands
/// before a path, such as a space or a quote, is kept, and so is punctuation after it. A path is taken to end at a
/// space, so the part of one after a space is left; a home folder with a space in it is taken out before this.
fn hide_paths(text: &str) -> String {
    static PATHS: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let paths = PATHS.get_or_init(|| {
        regex::Regex::new(r#"(^|[\s"'(=:,\[])((?:[A-Za-z]:[\\/]|\\\\[^\\\s"'<>|]+\\|~[\\/]|/[^/\s"'<>|]+/)[^\s"'<>|]*)"#).expect("a valid pattern")
    });
    paths
        .replace_all(text, |found: &regex::Captures| {
            let path = &found[2];
            let kept = path.trim_end_matches(['.', ',', ';', ':', ')', ']', '!', '?']);
            format!("{}{PATH}{}", &found[1], &path[kept.len()..])
        })
        .into_owned()
}

/// Text to be sent away with what it says kept whole: as for the log, and without the paths of files and folders. For
/// fields whose values are words the program chose, which a name the user gave something could happen to match.
pub(crate) fn for_analytics(text: &str) -> String {
    hide_paths(&for_log(text))
}

/// Text to be sent away, such as the message of a crash report: as [`for_analytics`], and without the names the user
/// gave things. A name is replaced only where it stands as whole words, so that one which is also an ordinary word
/// does not cut into other words.
pub(crate) fn for_sending(text: &str) -> String {
    let mut hidden = for_analytics(text);
    let Ok(names) = NAMES.read() else { return hidden };
    for name in names.iter() {
        if !hidden.contains(name.as_str()) {
            continue;
        }
        let whole = |before: Option<char>, after: Option<char>| {
            !before.is_some_and(char::is_alphanumeric) && !after.is_some_and(char::is_alphanumeric)
        };
        let mut replaced = String::with_capacity(hidden.len());
        let mut rest = hidden.as_str();
        let mut before = None;
        while let Some(at) = rest.find(name.as_str()) {
            let previous = rest[..at].chars().next_back().or(before);
            let after = rest[at + name.len()..].chars().next();
            replaced.push_str(&rest[..at]);
            replaced.push_str(if whole(previous, after) { NAME } else { name });
            before = name.chars().next_back();
            rest = &rest[at + name.len()..];
        }
        replaced.push_str(rest);
        hidden = replaced;
    }
    hidden
}

/// The patterns of credentials in the forms programs and libraries write them: headers, bearer tokens, quoted fields
/// of JSON and debug output, and keys in the form OpenAI and Anthropic give them.
fn log_patterns() -> &'static [(regex::Regex, &'static str)] {
    static PATTERNS: std::sync::OnceLock<Vec<(regex::Regex, &'static str)>> = std::sync::OnceLock::new();
    PATTERNS.get_or_init(|| {
        let pattern = |text: &str| regex::Regex::new(text).expect("a valid pattern");
        vec![
            // `Authorization: Basic …`, `x-api-key: …` and the like, to the end of the line.
            (pattern(r#"(?im)\b((?:proxy-)?authorization|x-api-key|api-key|cookie|set-cookie)(\s*:\s*)[^\r\n]+"#), "${1}${2}REDACTED_SECRET"),
            (pattern(r"(?i)\b(bearer|basic)(\s+)[A-Za-z0-9._~+/=-]{8,}"), "${1}${2}REDACTED_TOKEN"),
            (pattern(r"\bsk-[A-Za-z0-9_-]{16,}"), KEY),
            // Three base64 parts: a JSON web token.
            (pattern(r"\beyJ[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}"), TOKEN),
        ]
    })
}

/// Replaces the values of quoted fields whose name says they are secret: `"password": "…"` in JSON, and
/// `password: "…"` in debug output.
fn hide_quoted_fields(text: &str) -> String {
    static FIELD: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let field = FIELD.get_or_init(|| regex::Regex::new(r#"("?)([A-Za-z0-9_.:-]+)("?\s*:\s*)"((?:[^"\\]|\\.)*)""#).expect("a valid pattern"));
    field
        .replace_all(text, |found: &regex::Captures| match kind_of(&found[2]) {
            Some(kind) if !found[4].is_empty() && !found[4].starts_with(PREFIX) => format!("{}{}{}\"{kind}\"", &found[1], &found[2], &found[3]),
            _ => found[0].to_owned(),
        })
        .into_owned()
}

/// A line of the log with every secret the application holds, and everything that looks like a credential, replaced.
pub(crate) fn for_log(text: &str) -> String {
    let mut hidden = hide_quoted_fields(&redact(&hide_known(text)));
    for (pattern, replacement) in log_patterns() {
        if pattern.is_match(&hidden) {
            hidden = pattern.replace_all(&hidden, *replacement).into_owned();
        }
    }
    hidden
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_secret_the_application_holds_is_replaced_wherever_it_turns_up() {
        remember("pa55-word-for-the-log-test");
        remember("pa55-word-for-the-log-test-and-more");
        remember("abc");
        let line = for_log("driver said: login with pa55-word-for-the-log-test-and-more failed (pa55-word-for-the-log-test)");
        assert_eq!(line, "driver said: login with REDACTED_SECRET failed (REDACTED_SECRET)");
        assert_eq!(for_log("abc stays: too short to be looked for"), "abc stays: too short to be looked for");
    }

    #[test]
    fn credentials_in_the_forms_libraries_write_them_are_replaced_in_the_log() {
        for (given, expected) in [
            ("authorization: Basic dXNlcjpwYXNzd29yZA==", "authorization: REDACTED_SECRET"),
            ("headers: {\"x-api-key\": \"k1234567890\"}", "headers: {\"x-api-key\": \"REDACTED_KEY\"}"),
            ("sending Bearer abcdefghijklmnop to the server", "sending Bearer REDACTED_TOKEN to the server"),
            ("key sk-ant-api03-abcdefghijklmnopqrstuv was refused", "key REDACTED_KEY was refused"),
            ("token eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.c2lnbmF0dXJlLXZhbHVl ends", "token REDACTED_TOKEN ends"),
            (r#"{"api_key":"abc","password":"x\"y","name":"Sales"}"#, r#"{"api_key":"REDACTED_KEY","password":"REDACTED_PASSWORD","name":"Sales"}"#),
            (r#"Profile { name: "Sales", password: "hunter2" }"#, r#"Profile { name: "Sales", password: "REDACTED_PASSWORD" }"#),
            ("Server=db;UID=jsmith;PWD=hunter2;", "Server=db;UID=REDACTED_USERNAME;PWD=REDACTED_PASSWORD;"),
        ] {
            assert_eq!(for_log(given), expected, "{given}");
        }
    }

    #[test]
    fn what_is_sent_away_has_no_paths_and_no_names_of_the_users() {
        remember_name("Regional Sales");
        remember_name("Prod");
        for (given, expected) in [
            ("could not open /home/jordan/Reports/pay.akh.", "could not open <path>."),
            ("in ~/Reports/x.akh and ~\\AppData\\y", "in <path> and <path>"),
            (r"saved C:\Users\Jordan\pay.akh", "saved <path>"),
            (r"share \\files\reports\x.akh missing", "share <path> missing"),
            ("path=\"/srv/data/x.db\"", "path=\"<path>\""),
            ("see https://apps.phobotic.io/akhsia/docs/", "see https://apps.phobotic.io/akhsia/docs/"),
            ("panicked at src/app.rs:12:5", "panicked at src/app.rs:12:5"),
            ("Regional Sales: 3 rows", "REDACTED_NAME: 3 rows"),
            ("Prod and Production differ", "REDACTED_NAME and Production differ"),
            ("ProdProd", "ProdProd"),
            ("(Prod)", "(REDACTED_NAME)"),
        ] {
            assert_eq!(for_sending(given), expected, "{given}");
        }
        // Analytics keeps the names: its values are the program's own words, which a name could match.
        assert_eq!(for_analytics("Prod"), "Prod");
    }

    #[test]
    fn an_ordinary_line_is_left_as_it_is() {
        for line in [
            "Akhsia 1.0.2 is available; this copy is 1.0.1. It was not installed.",
            "The query returned 120 rows in 35 ms",
            "connecting to 127.0.0.1:9",
            "Logging at DEBUG level",
        ] {
            assert_eq!(for_log(line), line);
        }
    }

    #[test]
    fn credentials_inside_other_values_are_replaced_and_the_rest_is_kept() {
        for (given, expected) in [
            ("db.example.com", "db.example.com"),
            ("https://jsmith:hunter2@db.example.com:443/x", "https://REDACTED_USERNAME:REDACTED_PASSWORD@db.example.com:443/x"),
            ("https://jsmith:hun/ter2@db.example.com", "https://REDACTED_USERNAME:REDACTED_PASSWORD@db.example.com"),
            ("postgres://jsmith@db/sales", "postgres://REDACTED_USERNAME@db/sales"),
            ("jsmith:hunter2@db.example.com", "REDACTED_USERNAME:REDACTED_PASSWORD@db.example.com"),
            ("jdbc:oracle:thin:scott/tiger@db:1521", "jdbc:oracle:thin:REDACTED_USERNAME/REDACTED_PASSWORD@db:1521"),
            ("https://db/x?user=jsmith&token=abc123&ssl=true", "https://db/x?user=REDACTED_USERNAME&token=REDACTED_TOKEN&ssl=true"),
            ("Server=db;UID=jsmith;PWD={a;b};Database=sales", "Server=db;UID=REDACTED_USERNAME;PWD=REDACTED_PASSWORD;Database=sales"),
            ("User ID=J Smith; Password = two words;", "User ID=REDACTED_USERNAME; Password = REDACTED_PASSWORD;"),
            ("host=db user=jsmith password='h 2' dbname=x", "host=db user=REDACTED_USERNAME password=REDACTED_PASSWORD dbname=x"),
            ("AccountKey=abc==;client_secret=s", "AccountKey=REDACTED_KEY;client_secret=REDACTED_SECRET"),
            ("authenticator=externalbrowser", "authenticator=externalbrowser"),
            ("ünï=1 @ nothing", "ünï=1 @ nothing"),
        ] {
            assert_eq!(redact(given), expected, "{given}");
            assert_eq!(redact(expected), expected, "a second pass changes nothing: {given}");
        }
    }

    #[test]
    fn a_sensitive_field_is_named_by_what_it_holds() {
        for (name, expected) in [("user", USERNAME), ("odbc_property:UID", USERNAME), ("odbc_property:Pwd", PASSWORD), ("private_key_password", PASSWORD), ("private_key_file", KEY), ("token", TOKEN), ("oauth_client_secret", SECRET), ("anything", SECRET)] {
            assert_eq!(stand_in(name), expected, "{name}");
        }
    }
}
