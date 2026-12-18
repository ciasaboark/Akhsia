//! Against a server on this computer, with a key that only exists for these tests.

use ring::signature::{RSA_PKCS1_SHA256, RsaKeyPair};
use serde_json::json;

use super::*;
use crate::providers::fake_server::{Answer, FakeServer};

const KEY: &[u8] = include_bytes!("../../tests/data/test-only-rsa.pk8");
const MODULUS: &str = "kRvjBp8sQWTKWMkC4hQ4tRMmVhRkD96n9ubf5yZnwb3Redqk9-uqYmdEJ7loE7XIHNPKXMtYqtWUZxRTc_kkB_rtKA0Al3sK8-8MtlVGMDYh6n-hwybvLjy6XB0czbSfq0FENWfiip7RGbfENePMDJNDvCNefRQGrJXKnCReu5b3caIqjuPF-UjH2-YaooiBrJES7oV7oGvrEG6yIiKN4b8vyGaGAuqestpsKxImF69ZernA0j6ngo9rB-lNEk9zzFPMmo2CJy9gFtZPGePDAdDeQD82oTtvD1EyzB4dtMhjdbVQept3s2ugck3LTskU73VGY4i8wLckdc_6AsPFdw";

fn keys() -> Value {
    json!({"keys": [{"kty": "RSA", "kid": "k1", "n": MODULUS, "e": "AQAB"}]})
}

fn signed(claims: &Value) -> String {
    let key = RsaKeyPair::from_der(KEY).unwrap();
    let body = format!("{}.{}", URL_SAFE_NO_PAD.encode(json!({"alg": "RS256", "kid": "k1"}).to_string()), URL_SAFE_NO_PAD.encode(claims.to_string()));
    let mut signature = vec![0; key.public().modulus_len()];
    key.sign(&RSA_PKCS1_SHA256, &SystemRandom::new(), body.as_bytes(), &mut signature).unwrap();
    format!("{body}.{}", URL_SAFE_NO_PAD.encode(signature))
}

fn claims() -> Value {
    json!({"iss": "iss", "aud": "app-1", "exp": now() + 600, "nonce": "n", "sub": "s", "email": "a@b.example", "email_verified": true})
}

fn endpoints(url: &str) -> Endpoints {
    Endpoints {
        issuer: "iss".into(),
        authorize: format!("{url}/authorize"),
        token: format!("{url}/token"),
        revoke: format!("{url}/revoke"),
        keys: format!("{url}/keys"),
        resource: "res".into(),
    }
}

fn query(url: &str, name: &str) -> Option<String> {
    Url::parse(url).unwrap().query_pairs().find(|(key, _)| key == name).map(|(_, value)| value.into_owned())
}

#[test]
fn an_identity_is_only_accepted_when_everything_about_it_fits() {
    assert!(verify(&signed(&claims()), &keys(), "iss", "app-1", "n", now()).is_ok());
    for (name, wrong) in [("iss", json!("other")), ("aud", json!("other")), ("exp", json!(now() - 600)), ("nonce", json!("other")), ("sub", json!("")), ("azp", json!("other"))] {
        let mut changed = claims();
        changed[name] = wrong;
        assert!(verify(&signed(&changed), &keys(), "iss", "app-1", "n", now()).is_err(), "{name}");
    }
    let good = signed(&claims());
    let mut forged = claims();
    forged["sub"] = json!("someone");
    let forged = signed(&forged);
    let swapped = format!("{}.{}", forged.rsplit_once('.').unwrap().0, good.rsplit_once('.').unwrap().1);
    assert!(verify(&swapped, &keys(), "iss", "app-1", "n", now()).is_err());
    let unsigned = format!("{}.{}.", URL_SAFE_NO_PAD.encode(r#"{"alg":"none"}"#), URL_SAFE_NO_PAD.encode(claims().to_string()));
    assert!(verify(&unsigned, &keys(), "iss", "app-1", "n", now()).is_err());
}

#[tokio::test]
async fn the_first_sign_in_registers_and_later_ones_use_what_was_issued() {
    let first = SignIn::start(endpoints("http://127.0.0.1:9"), Request { host_id: "urn:uuid:h".into(), client_id: None, email: None, port: 0 }).await.unwrap();
    assert_eq!(query(first.url(), "client_id").unwrap(), REGISTRATION_CLIENT);
    assert_eq!(query(first.url(), "agent_name_hint").unwrap(), "Akhsia");
    assert!(query(first.url(), "redirect_uri").unwrap().starts_with("http://127.0.0.1:"));
    assert_eq!(query(first.url(), "code_challenge").unwrap(), challenge(&first.verifier));
    let later = SignIn::start(endpoints("http://127.0.0.1:9"), Request { host_id: "urn:uuid:h".into(), client_id: Some("app-1".into()), email: Some("a@b.example".into()), port: 0 }).await.unwrap();
    assert_eq!(query(later.url(), "client_id").unwrap(), "app-1");
    assert_eq!(query(later.url(), "agent_name_hint"), None);
    assert_ne!(query(first.url(), "state"), query(later.url(), "state"));
}

#[tokio::test]
async fn the_browser_comes_back_and_the_code_is_exchanged() {
    // The token answer needs the nonce of the attempt, so the server is told its answers once that is known.
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let sign_in = SignIn::start(endpoints(&url), Request { host_id: "urn:uuid:h".into(), client_id: None, email: None, port: 0 }).await.unwrap();
    let mut identity = claims();
    identity["nonce"] = json!(sign_in.nonce);
    let answer = json!({"access_token": "access-value", "refresh_token": "refresh-value", "expires_in": 3600, "scope": SCOPES, "id_token": signed(&identity)});
    drop(listener);
    let address = url.trim_start_matches("http://").to_owned();
    let server = FakeServer::start_at(&address, vec![Answer::ok(answer.to_string()), Answer::ok(keys().to_string())]).await;
    let redirect = sign_in.redirect.clone();
    let state = sign_in.state.clone();
    let browser = tokio::spawn(async move {
        let client = http::client().unwrap();
        // An answer with another state is not taken.
        let stray = client.get(format!("{redirect}?code=x&state=wrong&client_id=app-1")).send().await.unwrap();
        assert_eq!(stray.status().as_u16(), 404);
        let real = client.get(format!("{redirect}?code=the-code&state={state}&client_id=app-1")).send().await.unwrap();
        assert!(real.text().await.unwrap().contains("close this window"));
    });
    let (_paste, pasted) = mpsc::channel(1);
    let session = sign_in.finish(pasted).await.unwrap();
    browser.await.unwrap();
    assert_eq!((session.client_id.as_str(), session.account.as_str()), ("app-1", "a@b.example"));
    assert_eq!(session.tokens.refresh.expose(), "refresh-value");
    let sent = &server.received()[0];
    assert!(sent.head.starts_with("POST /token"));
    assert!(sent.text.contains("grant_type=authorization_code") && sent.text.contains("client_id=app-1") && sent.text.contains("code=the-code"));
}

#[tokio::test]
async fn a_pasted_address_works_and_a_refusal_ends_the_attempt() {
    let sign_in = SignIn::start(endpoints("http://127.0.0.1:9"), Request { host_id: "h".into(), client_id: Some("app-1".into()), email: None, port: 0 }).await.unwrap();
    let address = format!("{}?error=access_denied&state={}", sign_in.redirect, sign_in.state);
    let (paste, pasted) = mpsc::channel(1);
    paste.send(address).await.unwrap();
    assert!(sign_in.finish(pasted).await.unwrap_err().message.contains("refused"));
}

#[tokio::test]
async fn a_sign_in_without_the_plan_keeps_the_registration() {
    let server = FakeServer::start(vec![Answer::ok(json!({"access_token": "a", "refresh_token": "r", "scope": "openid email"}).to_string())]).await;
    let sign_in = SignIn::start(endpoints(&server.url), Request { host_id: "h".into(), client_id: None, email: None, port: 0 }).await.unwrap();
    let (paste, pasted) = mpsc::channel(1);
    paste.send(format!("{}?code=c&state={}&client_id=app-1", sign_in.redirect, sign_in.state)).await.unwrap();
    let error = sign_in.finish(pasted).await.unwrap_err();
    assert_eq!(error.client_id.as_deref(), Some("app-1"));
}

#[tokio::test]
async fn refreshing_rotates_and_tells_when_only_a_new_sign_in_helps() {
    let server = FakeServer::start(vec![
        Answer::ok(json!({"access_token": "new-access", "refresh_token": "new-refresh", "expires_in": 100}).to_string()),
        Answer { status: 400, body: json!({"error": "refresh_token_reused"}).to_string() },
        Answer { status: 503, body: String::new() },
        Answer::ok(""),
    ])
    .await;
    let endpoints = endpoints(&server.url);
    let old = Secret::new("old-refresh");
    assert_eq!(refresh(&endpoints, "app-1", &old).await.unwrap().refresh.expose(), "new-refresh");
    assert!(matches!(refresh(&endpoints, "app-1", &old).await, Err(RefreshError::SignInAgain(_))));
    assert!(matches!(refresh(&endpoints, "app-1", &old).await, Err(RefreshError::Failed(_))));
    revoke(&endpoints, "app-1", &old).await.unwrap();
    assert!(server.received()[3].text.contains("token_type_hint=refresh_token"));
}
