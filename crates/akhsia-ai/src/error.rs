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
        }
    }
}

/// A failure to get an answer. The detail has already had secrets removed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProviderError {
    pub kind: ErrorKind,
    detail: String,
}

impl ProviderError {
    /// `secrets` are removed from `detail`, which often repeats parts of the request.
    pub fn new(kind: ErrorKind, detail: impl AsRef<str>, secrets: &[&str]) -> Self {
        Self { kind, detail: crate::redact::redact(detail.as_ref(), secrets) }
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
