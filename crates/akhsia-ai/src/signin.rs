//! "Sign in with ChatGPT" for an open-source application running on the user's own computer, as OpenAI documents it:
//! <https://developers.openai.com/siwc/token-sharing-open-source>.
//!
//! The browser is sent to OpenAI with a fresh PKCE challenge, and comes back to a listener on 127.0.0.1. The first
//! sign-in registers this installation and is given a client ID of its own, which later sign-ins and refreshes use.
//! Nothing here keeps anything; the application stores what is returned.

use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use reqwest::Url;
use ring::rand::{SecureRandom, SystemRandom};
use serde_json::Value;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc;

use crate::connection::Secret;
use crate::error::{ErrorKind, ProviderError};
use crate::http;

/// The port asked for. Any other free port will do, since only the port of the address may differ between sign-ins.
pub const PREFERRED_PORT: u16 = 1455;

const CALLBACK_PATH: &str = "/auth/callback";
const REGISTRATION_CLIENT: &str = "dynamic_agent_client";
const APP_NAME: &str = "Akhsia";
const PLAN_SCOPE: &str = "chatgpt.tokens.use.direct";
const SCOPES: &str = "openid profile email offline_access resource.invoke chatgpt.tokens.use.direct";

/// How long the user has to finish in the browser.
const PATIENCE: Duration = Duration::from_secs(10 * 60);
/// How long one request to the listener may take to arrive.
const REQUEST_PATIENCE: Duration = Duration::from_secs(10);
const MAX_REQUEST_BYTES: usize = 16 * 1024;
/// How far the clocks of this computer and of OpenAI may differ, in seconds.
const CLOCK_LEEWAY: i64 = 5;

/// Refresh errors that only a new sign-in can mend.
const SIGN_IN_AGAIN: [&str; 6] = [
    "invalid_grant",
    "invalid_refresh_token",
    "token_expired",
    "refresh_token_expired",
    "refresh_token_invalidated",
    "refresh_token_reused",
];

/// Where OpenAI is. Tests point these at a server of their own.
#[derive(Clone, Debug)]
pub struct Endpoints {
    pub issuer: String,
    pub authorize: String,
    pub token: String,
    pub revoke: String,
    pub keys: String,
    /// What the tokens are for.
    pub resource: String,
}

impl Default for Endpoints {
    fn default() -> Self {
        let issuer = "https://auth.openai.com";
        Self {
            issuer: issuer.to_owned(),
            authorize: format!("{issuer}/api/accounts/authorize"),
            token: format!("{issuer}/api/accounts/oauth/token"),
            revoke: format!("{issuer}/api/accounts/oauth/revoke"),
            keys: format!("{issuer}/.well-known/jwks.json"),
            resource: "https://api.openai.com/v1".to_owned(),
        }
    }
}

/// What is known before a sign-in starts.
#[derive(Clone, Debug)]
pub struct Request {
    /// A random identifier of this installation that stays the same. It says nothing about the user.
    pub host_id: String,
    /// The client ID issued by an earlier sign-in.
    pub client_id: Option<String>,
    /// The address signed in with before.
    pub email: Option<String>,
    pub port: u16,
}

/// A finished sign-in.
#[derive(Clone, Debug)]
pub struct Session {
    pub client_id: String,
    pub tokens: Tokens,
    /// How the account is shown: its verified email address, or its name.
    pub account: String,
}

#[derive(Clone, Debug)]
pub struct Tokens {
    pub access: Secret,
    pub refresh: Secret,
    /// When the access token stops working, in seconds since 1970.
    pub expires_at: i64,
}

#[derive(Clone, Debug)]
pub struct SignInError {
    pub message: String,
    /// A client ID that was issued before things went wrong, worth keeping for the next try.
    pub client_id: Option<String>,
}

impl SignInError {
    fn new(message: impl Into<String>) -> Self {
        Self { message: message.into(), client_id: None }
    }
}

impl From<ProviderError> for SignInError {
    fn from(error: ProviderError) -> Self {
        Self::new(error.full_message())
    }
}

#[derive(Clone, Debug)]
pub enum RefreshError {
    /// The sign-in has ended; only the user can start another.
    SignInAgain(ProviderError),
    /// Something else, which may pass. The tokens are still worth keeping.
    Failed(ProviderError),
}

/// A sign-in waiting for the browser.
pub struct SignIn {
    endpoints: Endpoints,
    listener: TcpListener,
    redirect: String,
    state: String,
    nonce: String,
    verifier: String,
    url: String,
    client_id: Option<String>,
}

fn random() -> Result<String, SignInError> {
    let mut bytes = [0_u8; 32];
    SystemRandom::new().fill(&mut bytes).map_err(|_| SignInError::new("No random numbers are available."))?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

fn challenge(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(ring::digest::digest(&ring::digest::SHA256, verifier.as_bytes()))
}

impl SignIn {
    /// Opens the listener and works out the address to send the browser to.
    pub async fn start(endpoints: Endpoints, request: Request) -> Result<Self, SignInError> {
        let listener = match TcpListener::bind(("127.0.0.1", request.port)).await {
            Ok(listener) => listener,
            Err(_) => TcpListener::bind(("127.0.0.1", 0))
                .await
                .map_err(|error| SignInError::new(format!("No port can be opened for the browser to answer on: {error}")))?,
        };
        let port = listener.local_addr().map_err(|error| SignInError::new(error.to_string()))?.port();
        let redirect = format!("http://127.0.0.1:{port}{CALLBACK_PATH}");
        let (state, nonce, verifier) = (random()?, random()?, random()?);
        let mut url = Url::parse(&endpoints.authorize).map_err(|error| SignInError::new(error.to_string()))?;
        {
            let mut query = url.query_pairs_mut();
            query.append_pair("client_id", request.client_id.as_deref().unwrap_or(REGISTRATION_CLIENT));
            if request.client_id.is_none() {
                query.append_pair("agent_name_hint", APP_NAME);
            } else if let Some(email) = request.email.as_deref().filter(|email| email.contains('@')) {
                query.append_pair("login_hint", email);
            }
            query
                .append_pair("ext_agent_host_id", &request.host_id)
                .append_pair("response_type", "code")
                .append_pair("redirect_uri", &redirect)
                .append_pair("scope", SCOPES)
                .append_pair("resource", &endpoints.resource)
                .append_pair("state", &state)
                .append_pair("nonce", &nonce)
                .append_pair("code_challenge_method", "S256")
                .append_pair("code_challenge", &challenge(&verifier));
        }
        Ok(Self { endpoints, listener, redirect, state, nonce, verifier, url: url.into(), client_id: request.client_id })
    }

    /// The address to open in the browser.
    pub fn url(&self) -> &str {
        &self.url
    }

    /// Waits for the browser to come back, or for the address it ended on to be pasted, and finishes the sign-in.
    pub async fn finish(self, mut pasted: mpsc::Receiver<String>) -> Result<Session, SignInError> {
        let callback = tokio::time::timeout(PATIENCE, async {
            let mut pasting = true;
            loop {
                tokio::select! {
                    accepted = self.listener.accept() => {
                        let Ok((stream, _)) = accepted else { continue };
                        if let Some(callback) = self.answer(stream).await {
                            return callback;
                        }
                    }
                    text = pasted.recv(), if pasting => match text {
                        None => pasting = false,
                        Some(text) => if let Some(callback) = self.callback(text.trim()) {
                            return callback;
                        }
                    }
                }
            }
        })
        .await
        .map_err(|_| SignInError::new("The sign-in was not finished in time."))??;
        self.exchange(callback).await
    }

    /// Reads what came back, if it is the answer to this sign-in. Anything else is ignored.
    fn callback(&self, address: &str) -> Option<Result<Callback, SignInError>> {
        let url = Url::parse(&self.redirect).ok()?.join(address).ok()?;
        if url.path() != CALLBACK_PATH {
            return None;
        }
        let find = |name: &str| url.query_pairs().find(|(key, _)| key == name).map(|(_, value)| value.into_owned());
        // Before anything else: an answer to another request, or a made-up one, is not looked at.
        if find("state").as_deref() != Some(&self.state) {
            return None;
        }
        if let Some(error) = find("error") {
            let message = if error == "access_denied" { "The sign-in was refused.".to_owned() } else { format!("The sign-in failed: {error}") };
            return Some(Err(SignInError::new(crate::redact::redact(&message, &[]))));
        }
        let Some(code) = find("code") else { return Some(Err(SignInError::new("The answer from the sign-in has no code."))) };
        let issued = find("client_id");
        let client_id = match (&self.client_id, issued) {
            (None, Some(issued)) if issued != REGISTRATION_CLIENT => issued,
            (None, _) => return Some(Err(SignInError::new("The sign-in did not register this application."))),
            (Some(known), Some(issued)) if *known != issued => {
                return Some(Err(SignInError::new("The sign-in answered for another registration.")));
            }
            (Some(known), _) => known.clone(),
        };
        Some(Ok(Callback { code, client_id }))
    }

    async fn answer(&self, mut stream: TcpStream) -> Option<Result<Callback, SignInError>> {
        let request = tokio::time::timeout(REQUEST_PATIENCE, async {
            let mut request = Vec::new();
            let mut chunk = [0_u8; 1024];
            while !request.contains(&b'\n') && request.len() < MAX_REQUEST_BYTES {
                match stream.read(&mut chunk).await {
                    Ok(0) | Err(_) => break,
                    Ok(read) => request.extend_from_slice(&chunk[..read]),
                }
            }
            request
        })
        .await
        .ok()?;
        let line = String::from_utf8_lossy(&request);
        let mut words = line.lines().next()?.split(' ');
        let callback = match (words.next(), words.next()) {
            (Some("GET"), Some(target)) if target.starts_with('/') && !target.starts_with("//") => self.callback(target),
            _ => None,
        };
        let (status, said) = match &callback {
            Some(Ok(_)) => ("200 OK", "You can close this window and go back to Akhsia."),
            Some(Err(_)) => ("200 OK", "The sign-in did not work. Go back to Akhsia to see why."),
            None => ("404 Not Found", "There is nothing here."),
        };
        let page = format!("<!doctype html><meta charset=\"utf-8\"><title>Akhsia</title><p>{said}</p>");
        let response = format!(
            "HTTP/1.1 {status}\r\ncontent-type: text/html; charset=utf-8\r\ncache-control: no-store\r\nreferrer-policy: no-referrer\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{page}",
            page.len()
        );
        let _ = stream.write_all(response.as_bytes()).await;
        let _ = stream.shutdown().await;
        callback
    }

    async fn exchange(&self, callback: Callback) -> Result<Session, SignInError> {
        let Callback { code, client_id } = callback;
        let keep = |mut error: SignInError| {
            error.client_id = Some(client_id.clone());
            error
        };
        let form = [
            ("grant_type", "authorization_code"),
            ("client_id", &client_id),
            ("code", &code),
            ("code_verifier", &self.verifier),
            ("redirect_uri", &self.redirect),
            ("resource", &self.endpoints.resource),
        ];
        let now = now();
        let answer = post(&self.endpoints.token, &form, &[&code, &self.verifier]).await.map_err(|(_, error)| keep(error.into()))?;
        let scope = answer["scope"].as_str().unwrap_or_default();
        if !scope.split_whitespace().any(|granted| granted == PLAN_SCOPE) {
            return Err(keep(SignInError::new(
                "The sign-in worked, but using your ChatGPT plan was not allowed. Connect again and allow it.",
            )));
        }
        let tokens = tokens(&answer, now).map_err(|error| keep(error.into()))?;
        let identity = answer["id_token"].as_str().ok_or_else(|| keep(SignInError::new("The sign-in did not say who signed in.")))?;
        let keys = http::json(http::client().map_err(|error| keep(error.into()))?.get(&self.endpoints.keys), &[])
            .await
            .map_err(|error| keep(error.into()))?;
        let claims = verify(identity, &keys, &self.endpoints.issuer, &client_id, &self.nonce, now)
            .map_err(|reason| keep(SignInError::new(format!("The proof of who signed in was not accepted: {reason}."))))?;
        let email = claims["email"].as_str().filter(|_| claims["email_verified"] == true);
        let account = email.or_else(|| claims["name"].as_str()).or_else(|| claims["sub"].as_str()).unwrap_or_default().to_owned();
        Ok(Session { client_id, tokens, account })
    }
}

struct Callback {
    code: String,
    client_id: String,
}

fn now() -> i64 {
    chrono::Utc::now().timestamp()
}

fn tokens(answer: &Value, now: i64) -> Result<Tokens, ProviderError> {
    let token = |name: &str| {
        answer[name]
            .as_str()
            .filter(|token| !token.is_empty())
            .map(Secret::new)
            .ok_or_else(|| ProviderError::protocol(format!("The answer has no {name}")))
    };
    Ok(Tokens { access: token("access_token")?, refresh: token("refresh_token")?, expires_at: now + answer["expires_in"].as_i64().unwrap_or(3600) })
}

/// Sends a form. A failure comes with the error code of the answer, when it has one.
async fn post(url: &str, form: &[(&str, &str)], secrets: &[&str]) -> Result<Value, (String, ProviderError)> {
    let request = http::client().map_err(|error| (String::new(), error))?.post(url).header("content-type", "application/x-www-form-urlencoded").body(encode(form));
    let mut response = request
        .send()
        .await
        .map_err(|error| (String::new(), ProviderError::new(ErrorKind::Unreachable, error.without_url().to_string(), secrets)))?;
    let status = response.status();
    let mut body = Vec::new();
    while body.len() < MAX_REQUEST_BYTES * 4 {
        match response.chunk().await {
            Ok(Some(chunk)) => body.extend_from_slice(&chunk),
            _ => break,
        }
    }
    let value: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
    if status.is_success() {
        return Ok(value);
    }
    let code = value["error"].as_str().or_else(|| value["error"]["code"].as_str()).unwrap_or_default().to_owned();
    // Only the code is repeated: the rest of such an answer may repeat what was sent.
    let detail = format!("HTTP {}: {code}", status.as_u16());
    let kind = ProviderError::kind_of_status(status.as_u16());
    Err((code, ProviderError::new(kind, detail, secrets)))
}

fn encode(form: &[(&str, &str)]) -> String {
    let mut url = Url::parse("http://localhost/").expect("a fixed address");
    url.query_pairs_mut().extend_pairs(form);
    url.query().unwrap_or_default().to_owned()
}

/// Gets new tokens. The refresh token that comes back replaces the one used.
pub async fn refresh(endpoints: &Endpoints, client_id: &str, refresh_token: &Secret) -> Result<Tokens, RefreshError> {
    let form = [
        ("grant_type", "refresh_token"),
        ("client_id", client_id),
        ("refresh_token", refresh_token.expose()),
        ("resource", &endpoints.resource),
    ];
    let now = now();
    match post(&endpoints.token, &form, &[refresh_token.expose()]).await {
        Ok(answer) => tokens(&answer, now).map_err(RefreshError::Failed),
        Err((code, _)) if SIGN_IN_AGAIN.contains(&code.as_str()) => {
            Err(RefreshError::SignInAgain(ProviderError::new(ErrorKind::Authentication, format!("The ChatGPT sign-in has ended ({code}). Connect again."), &[])))
        }
        Err((_, error)) => Err(RefreshError::Failed(error)),
    }
}

/// Ends the sign-in at OpenAI.
pub async fn revoke(endpoints: &Endpoints, client_id: &str, refresh_token: &Secret) -> Result<(), ProviderError> {
    let form = [("token", refresh_token.expose()), ("token_type_hint", "refresh_token"), ("client_id", client_id)];
    post(&endpoints.revoke, &form, &[refresh_token.expose()]).await.map(drop).map_err(|(_, error)| error)
}

/// Checks the signature and the claims of an ID token, and returns the claims.
fn verify(token: &str, keys: &Value, issuer: &str, client_id: &str, nonce: &str, now: i64) -> Result<Value, &'static str> {
    let decode = |part: &str| URL_SAFE_NO_PAD.decode(part).map_err(|_| "it is not encoded as expected");
    let parse = |bytes: Vec<u8>| serde_json::from_slice::<Value>(&bytes).map_err(|_| "it cannot be read");
    let (signed, signature) = token.rsplit_once('.').ok_or("it has no signature")?;
    let (header, claims) = signed.split_once('.').ok_or("it has no claims")?;
    let header = parse(decode(header)?)?;
    if header["alg"] != "RS256" {
        return Err("it is signed in an unexpected way");
    }
    let key = keys["keys"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|key| key["kty"] == "RSA" && header["kid"].is_string() && key["kid"] == header["kid"])
        .ok_or("its key is not one of OpenAI's")?;
    let part = |name: &str| decode(key[name].as_str().unwrap_or_default());
    ring::signature::RsaPublicKeyComponents { n: part("n")?, e: part("e")? }
        .verify(&ring::signature::RSA_PKCS1_2048_8192_SHA256, signed.as_bytes(), &decode(signature)?)
        .map_err(|_| "the signature does not match")?;
    let claims = parse(decode(claims)?)?;
    if claims["iss"] != issuer {
        return Err("someone else issued it");
    }
    let audience = &claims["aud"];
    let several = audience.as_array().is_some_and(|all| all.len() > 1);
    if !(audience == client_id || audience.as_array().is_some_and(|all| all.iter().any(|one| one == client_id))) {
        return Err("it was issued to another application");
    }
    if (several || !claims["azp"].is_null()) && claims["azp"] != client_id {
        return Err("it was issued for another application");
    }
    if claims["exp"].as_i64().is_none_or(|expires| expires + CLOCK_LEEWAY < now) {
        return Err("it has expired");
    }
    if claims["nonce"] != nonce {
        return Err("it answers another sign-in");
    }
    if claims["sub"].as_str().is_none_or(str::is_empty) {
        return Err("it names nobody");
    }
    Ok(claims)
}

#[cfg(test)]
mod tests;
