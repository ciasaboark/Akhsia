//! Taking secrets out of text before it is shown, logged or sent anywhere.

/// Stands in for a secret.
pub const REDACTED: &str = "[redacted]";

/// A secret shorter than this would match too much ordinary text to be replaced.
const MIN_SECRET_CHARS: usize = 4;

/// Prefixes of credentials that are recognisable on their own, for secrets that are not known in advance.
const TOKEN_PREFIXES: [&str; 3] = ["sk-", "eyJ", "oaiapp_secret_"];

/// How long a word with a known prefix has to be to be taken for a credential.
const MIN_TOKEN_CHARS: usize = 20;

/// Replaces every known secret, and every word that looks like a credential, with [`REDACTED`].
pub fn redact(text: &str, secrets: &[&str]) -> String {
    let mut text = text.to_owned();
    for secret in secrets.iter().filter(|secret| secret.chars().count() >= MIN_SECRET_CHARS) {
        text = text.replace(secret, REDACTED);
    }
    let is_part = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.');
    let mut out = String::with_capacity(text.len());
    let mut word = String::new();
    let flush = |word: &mut String, out: &mut String| {
        if word.len() >= MIN_TOKEN_CHARS && TOKEN_PREFIXES.iter().any(|prefix| word.starts_with(prefix)) {
            out.push_str(REDACTED);
        } else {
            out.push_str(word);
        }
        word.clear();
    };
    for c in text.chars() {
        if is_part(c) {
            word.push(c);
        } else {
            flush(&mut word, &mut out);
            out.push(c);
        }
    }
    flush(&mut word, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_and_recognisable_secrets_are_replaced() {
        // Made up here, so that no file holds anything that looks like a real key.
        let token = format!("sk-{}", "a1".repeat(12));
        let text = format!("key hunter2-secret and Bearer {token} rejected for sk-1");
        assert_eq!(
            redact(&text, &["hunter2-secret"]),
            "key [redacted] and Bearer [redacted] rejected for sk-1"
        );
    }

    #[test]
    fn very_short_secrets_do_not_blank_ordinary_text() {
        assert_eq!(redact("a cat sat", &["a"]), "a cat sat");
    }
}
