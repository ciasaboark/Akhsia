//! Keeping user names, passwords and other secrets out of what is sent to the provider. Fields that are known to be
//! sensitive are replaced as a whole; in any other text, the parts that look like credentials are replaced. This is
//! an attempt and not a promise: a secret written some other way is not recognized.

/// What every stand-in for a hidden value starts with.
pub(super) const PREFIX: &str = "REDACTED_";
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
pub(super) fn stand_in(name: &str) -> &'static str {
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
pub(super) fn redact(text: &str) -> String {
    hide_pairs(&hide_user_info(text))
}

#[cfg(test)]
mod tests {
    use super::*;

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
