//! The HTTP shared by the adapters: one client, answers read line by line as they arrive, and failures put in the
//! terms of [`ProviderError`].

use std::sync::OnceLock;
use std::time::Duration;

use reqwest::{Client, RequestBuilder, Response};
use serde_json::Value;

use crate::error::{ErrorKind, ProviderError};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);

/// The longest silence in an answer. A large local model can take minutes to load before it says anything.
const READ_TIMEOUT: Duration = Duration::from_secs(600);

/// The most of an error body that is kept, in bytes.
const MAX_ERROR_BYTES: usize = 4_000;

/// The longest single line of a stream. A longer one means the answer is not what it claims to be.
const MAX_LINE_BYTES: usize = 16 * 1024 * 1024;

/// The client for every request. Redirects are not followed, so that credentials never go to another address.
pub(crate) fn client() -> Result<Client, ProviderError> {
    static CLIENT: OnceLock<Client> = OnceLock::new();
    if let Some(client) = CLIENT.get() {
        return Ok(client.clone());
    }
    // The connection library leaves the choice of encryption provider to the program. A second choice is ignored.
    let _ = rustls::crypto::ring::default_provider().install_default();
    let client = Client::builder()
        .connect_timeout(CONNECT_TIMEOUT)
        .read_timeout(READ_TIMEOUT)
        .redirect(reqwest::redirect::Policy::none())
        .user_agent(concat!("Akhsia/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|error| ProviderError::new(ErrorKind::Unreachable, error.to_string(), &[]))?;
    Ok(CLIENT.get_or_init(|| client).clone())
}

/// Describes a failure to send or read. The causes carry the useful part, such as "connection refused".
fn transport_error(error: &reqwest::Error, secrets: &[&str]) -> ProviderError {
    let mut detail = error.to_string();
    let mut source = std::error::Error::source(error);
    while let Some(cause) = source {
        detail.push_str(": ");
        detail.push_str(&cause.to_string());
        source = cause.source();
    }
    ProviderError::new(ErrorKind::Unreachable, detail, secrets)
}

/// The message inside the error body of any of the providers, or the body itself.
fn error_detail(body: &str) -> String {
    serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|value| {
            let error = value.get("error").unwrap_or(&value);
            error.as_str().or_else(|| error.get("message").and_then(Value::as_str)).map(str::to_owned)
        })
        .unwrap_or_else(|| body.to_owned())
}

/// Sends a request and checks the status.
pub(crate) async fn send(request: RequestBuilder, secrets: &[&str]) -> Result<Response, ProviderError> {
    let mut response = request.send().await.map_err(|error| transport_error(&error, secrets))?;
    let status = response.status();
    if status.is_success() {
        return Ok(response);
    }
    let mut body = Vec::new();
    while body.len() < MAX_ERROR_BYTES {
        match response.chunk().await {
            Ok(Some(chunk)) => body.extend_from_slice(&chunk),
            _ => break,
        }
    }
    body.truncate(MAX_ERROR_BYTES);
    let text = String::from_utf8_lossy(&body).into_owned();
    let detail = format!("HTTP {}: {}", status.as_u16(), error_detail(&text));
    if status.is_client_error()
        && let Some(limit) = crate::error::context_overflow(&text)
    {
        return Err(ProviderError::context_full(detail, limit, secrets));
    }
    Err(ProviderError::new(ProviderError::kind_of_status(status.as_u16()), detail, secrets))
}

pub(crate) async fn json(request: RequestBuilder, secrets: &[&str]) -> Result<Value, ProviderError> {
    let mut response = send(request, secrets).await?;
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|error| transport_error(&error, secrets))? {
        body.extend_from_slice(&chunk);
        if body.len() > MAX_LINE_BYTES {
            return Err(ProviderError::protocol("The answer is too large"));
        }
    }
    serde_json::from_slice(&body).map_err(|error| ProviderError::protocol(format!("Not valid JSON: {error}")))
}

/// Reads an answer one line at a time.
pub(crate) struct Lines {
    response: Response,
    buffer: Vec<u8>,
    ended: bool,
}

impl Lines {
    pub(crate) fn new(response: Response) -> Self {
        Self { response, buffer: Vec::new(), ended: false }
    }

    pub(crate) async fn next(&mut self, secrets: &[&str]) -> Result<Option<String>, ProviderError> {
        loop {
            if let Some(end) = self.buffer.iter().position(|byte| *byte == b'\n') {
                let mut line: Vec<u8> = self.buffer.drain(..=end).collect();
                line.pop();
                if line.last() == Some(&b'\r') {
                    line.pop();
                }
                return Ok(Some(String::from_utf8_lossy(&line).into_owned()));
            }
            if self.ended {
                if self.buffer.is_empty() {
                    return Ok(None);
                }
                return Ok(Some(String::from_utf8_lossy(&std::mem::take(&mut self.buffer)).into_owned()));
            }
            match self.response.chunk().await.map_err(|error| transport_error(&error, secrets))? {
                Some(chunk) => self.buffer.extend_from_slice(&chunk),
                None => self.ended = true,
            }
            if self.buffer.len() > MAX_LINE_BYTES {
                return Err(ProviderError::protocol("A line of the answer is too long"));
            }
        }
    }

    /// The data of the next server-sent event, as JSON. Both providers that use these put the type of the event
    /// inside the data, so the other fields are not needed.
    pub(crate) async fn next_event(&mut self, secrets: &[&str]) -> Result<Option<Value>, ProviderError> {
        let mut data = String::new();
        while let Some(line) = self.next(secrets).await? {
            if let Some(rest) = line.strip_prefix("data:") {
                if !data.is_empty() {
                    data.push('\n');
                }
                data.push_str(rest.strip_prefix(' ').unwrap_or(rest));
            } else if line.is_empty() && !data.is_empty() {
                break;
            }
        }
        if data.is_empty() || data == "[DONE]" {
            return Ok(None);
        }
        serde_json::from_str(&data)
            .map(Some)
            .map_err(|error| ProviderError::protocol(format!("An event is not valid JSON: {error}")))
    }
}
