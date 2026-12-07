//! What can go wrong with a provider, in terms the user interface can act on.

use std::fmt;

/// The longest message shown before the user asks for more, in characters.
const SHORT_MESSAGE_CHARS: usize = 120;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorKind {
    /// The credentials were not accepted.
    Authentication,
    /// The server could not be reached.
    Unreachable,
    /// The server is there but failing.
    ServiceDown,
    /// Too many requests, or the provider's own allowance is used up.
    RateLimited,
    /// The request was not accepted, for example for a model that does not exist.
    Rejected,
    /// The answer could not be understood.
    Protocol,
    /// The conversation is larger than the model can read. The agent shortens it and asks again.
    ContextFull,
}

impl ErrorKind {
    /// The simple explanation shown first.
    pub fn headline(self) -> &'static str {
        match self {
            Self::Authentication => "Authentication failed",
            Self::Unreachable => "The server could not be reached",
            Self::ServiceDown => "The service is unavailable",
            Self::RateLimited => "The provider's rate or usage limit was reached",
            Self::Rejected => "The provider rejected the request",
            Self::Protocol => "The provider's answer could not be read",
            Self::ContextFull => "This conversation is too long for the model's context window",
        }
    }
}

/// A failure to get an answer. The detail has already had secrets removed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProviderError {
    pub kind: ErrorKind,
    detail: String,
    /// For [`ErrorKind::ContextFull`], how many tokens the model can read, when the server said so.
    pub context_limit: Option<u64>,
}

impl ProviderError {
    /// `secrets` are removed from `detail`, which often repeats parts of the request.
    pub fn new(kind: ErrorKind, detail: impl AsRef<str>, secrets: &[&str]) -> Self {
        Self { kind, detail: crate::redact::redact(detail.as_ref(), secrets), context_limit: None }
    }

    /// A request that was larger than the model can read. `limit` is the size the server named, if it named one.
    pub fn context_full(detail: impl AsRef<str>, limit: Option<u64>, secrets: &[&str]) -> Self {
        Self { context_limit: limit, ..Self::new(ErrorKind::ContextFull, detail, secrets) }
    }

    pub fn protocol(detail: impl AsRef<str>) -> Self {
        Self::new(ErrorKind::Protocol, detail, &[])
    }

    /// The kind of failure that an HTTP status stands for.
    pub fn kind_of_status(status: u16) -> ErrorKind {
        match status {
            401 | 403 => ErrorKind::Authentication,
            429 => ErrorKind::RateLimited,
            500..=599 => ErrorKind::ServiceDown,
            _ => ErrorKind::Rejected,
        }
    }

    /// The headline, and the start of the detail on one line.
    pub fn short_message(&self) -> String {
        let line = self.detail.split_whitespace().collect::<Vec<_>>().join(" ");
        if line.is_empty() {
            return self.kind.headline().to_owned();
        }
        let mut short: String = line.chars().take(SHORT_MESSAGE_CHARS).collect();
        if short.len() < line.len() {
            short.push('…');
        }
        format!("{}: {short}", self.kind.headline())
    }

    /// Everything that is known about the failure.
    pub fn full_message(&self) -> String {
        if self.detail.is_empty() {
            self.kind.headline().to_owned()
        } else {
            format!("{}\n\n{}", self.kind.headline(), self.detail)
        }
    }
}

impl fmt::Display for ProviderError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.short_message())
    }
}

impl std::error::Error for ProviderError {}

/// The wording that servers use when a request is larger than the model can read. They differ: llama.cpp and LocalAI
/// say the request "exceeds the available context size", vLLM and OpenAI give the "maximum context length", LM Studio
/// refers to "n_keep" and the "context length". Returns `None` for any other text, and otherwise the size the text
/// names, if it names one.
pub fn context_overflow(text: &str) -> Option<Option<u64>> {
    const WORDING: [&str; 8] = [
        "exceeds the available context size",
        "exceed_context_size",
        "maximum context length",
        "context_length_exceeded",
        "n_keep",
        "cannot truncate prompt",
        "prompt is too long",
        "greater than the context length",
    ];
    let lower = text.to_lowercase();
    if !WORDING.iter().any(|wording| lower.contains(wording)) {
        return None;
    }
    // The size is named after these phrases, which are checked first: the request's own size is named in the same text.
    const NAMED_BEFORE: [&str; 6] = [
        "available context size (",
        "maximum context length is",
        "context length of only",
        "\"n_ctx\":",
        "context window of",
        "context size of",
    ];
    let named = NAMED_BEFORE.iter().find_map(|phrase| {
        let after = &lower[lower.find(phrase)? + phrase.len()..];
        let digits: String = after.chars().skip_while(|c| !c.is_ascii_digit()).take_while(|c| c.is_ascii_digit()).collect();
        digits.parse::<u64>().ok()
    });
    // Otherwise the smallest number is the size: a request is only refused for being larger than what can be read.
    Some(named.or_else(|| {
        lower.split(|c: char| !c.is_ascii_digit()).filter_map(|digits| digits.parse::<u64>().ok()).filter(|n| *n >= 256).min()
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_servers_wording_is_recognised_and_names_the_size_it_can_read() {
        // llama.cpp and LocalAI: the request is larger than the available context size.
        let localai = "rpc error: code = Internal desc = request (32849 tokens) exceeds the available context size (32768 tokens), try increasing it";
        assert_eq!(context_overflow(localai), Some(Some(32768)));
        // llama.cpp's server, with its structured error.
        let llamacpp = r#"{"error":{"code":400,"message":"the request exceeds the available context size, try increasing it","type":"exceed_context_size_error","n_prompt_tokens":40000,"n_ctx":32768}}"#;
        assert_eq!(context_overflow(llamacpp), Some(Some(32768)));
        // vLLM and OpenAI: the maximum is named, and the request is larger than it.
        let vllm = "This model's maximum context length is 32768 tokens. However, you requested 37055 tokens (4287 in the messages, 32768 in the completion).";
        assert_eq!(context_overflow(vllm), Some(Some(32768)));
        // LM Studio: a size that does not name the context.
        let lmstudio = "The number of tokens to keep from the initial prompt is greater than the context length";
        assert_eq!(context_overflow(lmstudio), Some(None));
    }

    #[test]
    fn other_errors_are_not_taken_for_a_full_context() {
        assert_eq!(context_overflow("model not found: qwen-missing"), None);
        assert_eq!(context_overflow("invalid api key"), None);
        assert_eq!(context_overflow(""), None);
    }

    #[test]
    fn an_overflow_is_a_context_full_error_with_the_size_it_named() {
        let error = ProviderError::context_full("HTTP 400: too big", Some(4096), &[]);
        assert_eq!(error.kind, ErrorKind::ContextFull);
        assert_eq!(error.context_limit, Some(4096));
        assert_eq!(ProviderError::new(ErrorKind::Rejected, "x", &[]).context_limit, None);
    }
}
