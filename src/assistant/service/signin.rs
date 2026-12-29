//! Signing a connection in to ChatGPT, keeping its tokens fresh, and signing it out.

use akhsia_ai::connection::{Connection, ConnectionKind, Secret};
use akhsia_ai::error::{ErrorKind, ProviderError};
use akhsia_ai::signin::{self, Endpoints, RefreshError, Request, Session, SignIn};

use super::{AssistantService, now_seconds};
use crate::application_database::assistant::StoredSecrets;
use crate::application_services::SharedDatabase;

/// An access token with less than this left, in seconds, is replaced before it is used.
const REFRESH_EARLY: i64 = 120;

/// A refresh token can only be used once, so only one refresh may be under way.
static REFRESHING: relm4::tokio::sync::Mutex<()> = relm4::tokio::sync::Mutex::const_new(());

/// The access token of a signed-in connection, refreshed when it is about to run out.
pub(super) async fn access_token(database: &SharedDatabase, endpoints: &Endpoints, connection: &str) -> Result<Secret, ProviderError> {
    let _one_at_a_time = REFRESHING.lock().await;
    let mut secrets = database.lock().await.ai_secrets(connection).await.map_err(ProviderError::protocol)?;
    if secrets.refresh_token.is_empty() {
        return Err(ProviderError::new(ErrorKind::Authentication, "Not signed in to ChatGPT. Connect in the connection's settings.", &[]));
    }
    let fresh = secrets.expires_at.is_some_and(|expires| expires > now_seconds() + REFRESH_EARLY);
    if fresh && !secrets.access_token.is_empty() {
        return Ok(secrets.access_token);
    }
    let client_id = secrets.client_id.clone().unwrap_or_default();
    let used = secrets.refresh_token.clone();
    match signin::refresh(endpoints, &client_id, &used).await {
        Ok(tokens) => {
            secrets.access_token = tokens.access.clone();
            secrets.refresh_token = tokens.refresh;
            secrets.expires_at = Some(tokens.expires_at);
            database.lock().await.replace_ai_tokens(connection, &used, &secrets).await.map_err(ProviderError::protocol)?;
            Ok(tokens.access)
        }
        Err(RefreshError::SignInAgain(error)) => {
            let emptied = StoredSecrets { client_id: secrets.client_id, ..StoredSecrets::default() };
            database.lock().await.replace_ai_tokens(connection, &used, &emptied).await.map_err(ProviderError::protocol)?;
            Err(error)
        }
        Err(RefreshError::Failed(error)) => Err(error),
    }
}

impl AssistantService {
    #[cfg(test)]
    pub(crate) fn sign_in_at(&mut self, endpoints: Endpoints) {
        self.endpoints = endpoints;
    }

    /// Starts a sign-in for a connection, which may not be saved yet. `secrets` are what is known of it.
    pub(crate) async fn start_sign_in(&self, connection: &Connection, secrets: &StoredSecrets) -> Result<SignIn, String> {
        let host_id = {
            let database = self.database();
            self.runtime.spawn(async move { database.lock().await.ai_host_id().await }).await.map_err(|_| String::from("The sign-in could not be started."))??
        };
        let request = Request { host_id, client_id: secrets.client_id.clone(), email: connection.account.clone(), port: signin::PREFERRED_PORT };
        let endpoints = self.endpoints.clone();
        self.runtime
            .spawn(async move { SignIn::start(endpoints, request).await })
            .await
            .map_err(|_| String::from("The sign-in could not be started."))?
            .map_err(|error| error.message)
    }

    /// Keeps a finished sign-in, and returns the connection as saved.
    pub(crate) async fn signed_in(&self, mut connection: Connection, session: Session) -> Result<(Connection, StoredSecrets), String> {
        debug_assert_eq!(connection.kind, ConnectionKind::OpenAiSignIn);
        connection.account = Some(session.account);
        let secrets = StoredSecrets {
            api_key: Secret::default(),
            access_token: session.tokens.access,
            refresh_token: session.tokens.refresh,
            expires_at: Some(session.tokens.expires_at),
            client_id: Some(session.client_id),
        };
        self.save_connection(&connection, Some(&secrets)).await?;
        Ok((connection, secrets))
    }

    /// Forgets the tokens of a connection, and asks OpenAI to end the sign-in. The registration is kept, so that
    /// connecting again does not make another. The error says that OpenAI did not confirm.
    pub(crate) async fn sign_out(&self, mut connection: Connection) -> Result<Connection, String> {
        let secrets = self.secrets(&connection.id).await?;
        connection.account = None;
        let emptied = StoredSecrets { client_id: secrets.client_id.clone(), ..StoredSecrets::default() };
        self.save_connection(&connection, Some(&emptied)).await?;
        self.end_sign_in(secrets).await.map(|()| connection)
    }

    pub(super) async fn end_sign_in(&self, secrets: StoredSecrets) -> Result<(), String> {
        let (Some(client_id), false) = (secrets.client_id, secrets.refresh_token.is_empty()) else { return Ok(()) };
        let endpoints = self.endpoints.clone();
        let unconfirmed = |why: String| format!("Signed out on this computer, but OpenAI did not confirm it. You can also remove Akhsia in your ChatGPT settings.\n\n{why}");
        self.runtime
            .spawn(async move { signin::revoke(&endpoints, &client_id, &secrets.refresh_token).await })
            .await
            .map_err(|_| unconfirmed(String::new()))?
            .map_err(|error| unconfirmed(error.full_message()))
    }
}
