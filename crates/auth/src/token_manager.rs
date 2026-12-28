//! Holds the tokens of the signed-in user and requests new ones before they expire.

use std::{
    future::Future,
    sync::{Arc, Mutex as StateLock, PoisonError},
    time::{Duration, SystemTime},
};

use tokio::sync::Mutex;

pub use retry::CallOutcome;

use crate::{
    client::AuthClient,
    credential_store::{CredentialStore, StoreError},
    device_code::{DeviceCode, MicrosoftTokens},
    error::AuthError,
    msal::MsalToken,
    secret::Secret,
    state::AuthState,
    streaming::{Offering, StreamingToken},
    xbox::{RelyingParty, XboxToken},
};

mod retry;

/// A token counts as expired this long before its expiry time, so that a
/// request made with it still arrives in time. The reference uses the same
/// value.
const EXPIRY_MARGIN: Duration = Duration::from_secs(60);

/// The time source of a [`TokenManager`]. A test passes a clock it can move.
pub type Clock = Arc<dyn Fn() -> SystemTime + Send + Sync>;

/// Returns a valid token for each service, and keeps the refresh token in
/// the credential store.
pub struct TokenManager {
    client: AuthClient,
    store: Box<dyn CredentialStore>,
    clock: Clock,
    /// Held while a token is requested, so that two callers that need the
    /// same expired token cause one request.
    tokens: Mutex<Tokens>,
    state: StateLock<AuthState>,
    /// The names of the regions of the last cloud token (#238). Apart from
    /// the tokens, whose lock is held while one is requested.
    cloud_regions: StateLock<Vec<String>>,
    /// Whose sign-in it is, once a web token has said so (#286). Apart from
    /// the tokens, as the regions are.
    identity: StateLock<Option<Identity>>,
}

/// Whose sign-in it is. It names the user, so it is never logged.
#[derive(Clone, PartialEq, Eq)]
pub struct Identity {
    /// The Xbox user ID.
    pub xuid: String,
    pub gamertag: Option<String>,
}

/// Every token is derived from the refresh token, along the chain
/// refresh token, access token, user token, XSTS token, streaming token.
#[derive(Default)]
struct Tokens {
    refresh_token: Option<Secret>,
    access: Option<Expiring<Secret>>,
    user: Option<XboxToken>,
    web: Option<XboxToken>,
    gssv: Option<XboxToken>,
    licensing: Option<XboxToken>,
    streaming: Option<Expiring<StreamingToken>>,
    cloud: Option<Expiring<StreamingToken>>,
}

impl Tokens {
    /// The streaming token held for `offering`.
    fn streaming(&self, offering: Offering) -> &Option<Expiring<StreamingToken>> {
        match offering {
            Offering::Home => &self.streaming,
            Offering::Cloud => &self.cloud,
        }
    }

    fn streaming_mut(&mut self, offering: Offering) -> &mut Option<Expiring<StreamingToken>> {
        match offering {
            Offering::Home => &mut self.streaming,
            Offering::Cloud => &mut self.cloud,
        }
    }
}

struct Expiring<T> {
    value: T,
    expires_at: SystemTime,
}

impl TokenManager {
    /// Creates a manager in the `SignedOut` state.
    pub fn new(client: AuthClient, store: Box<dyn CredentialStore>, clock: Clock) -> Self {
        Self {
            client,
            store,
            clock,
            tokens: Mutex::new(Tokens::default()),
            state: StateLock::new(AuthState::SignedOut),
            cloud_regions: StateLock::default(),
            identity: StateLock::default(),
        }
    }

    /// The sign-in state to display.
    pub fn state(&self) -> AuthState {
        self.state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Requests a device code and sets the state to `AwaitingUser`.
    pub async fn start_sign_in(&self) -> Result<DeviceCode, AuthError> {
        match self.client.request_device_code().await {
            Ok(code) => {
                self.set_state(code.awaiting_user(self.now()));
                Ok(code)
            }
            Err(error) => {
                self.set_state(AuthState::Failed);
                Err(error)
            }
        }
    }

    /// Waits until the user has signed in, then saves the refresh token and
    /// sets the state to `SignedIn`. A failure sets the state to `Failed`.
    pub async fn complete_sign_in<S, F>(&self, code: &DeviceCode, sleep: S) -> Result<(), AuthError>
    where
        S: Fn(Duration) -> F,
        F: Future<Output = ()>,
    {
        let result = self.poll_and_save(code, sleep).await;
        self.set_state(match result {
            Ok(()) => AuthState::SignedIn,
            Err(_) => AuthState::Failed,
        });
        result
    }

    /// Signs out: drops every token, reports `SignedOut` and deletes the
    /// stored refresh token.
    ///
    /// Returns the store error when the stored token could not be deleted.
    /// The user is then signed out of this run, and the next start would
    /// sign in again. The refresh token is not revoked at Microsoft.
    pub async fn sign_out(&self) -> Result<(), AuthError> {
        let mut tokens = self.tokens.lock().await;
        self.drop_sign_in(&mut tokens)?;
        Ok(())
    }

    /// Ends the use of this manager: drops every token and leaves the stored
    /// one, for another manager to use (#286). What still holds this one
    /// can ask for no token, and so save none, afterwards.
    pub async fn leave(&self) {
        let mut tokens = self.tokens.lock().await;
        self.drop_tokens(&mut tokens);
    }

    /// Whose sign-in it is: none until a web token was asked for, and after
    /// a sign-out.
    pub fn identity(&self) -> Option<Identity> {
        self.identity
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn set_identity(&self, identity: Option<Identity>) {
        *self.identity.lock().unwrap_or_else(PoisonError::into_inner) = identity;
    }

    /// Signs in with the stored refresh token, with no action of the user.
    ///
    /// Returns `false` when no refresh token is stored. A failure leaves
    /// the state at `SignedOut`. Only a rejected refresh deletes the stored
    /// token; after any other failure, such as no network, it stays for
    /// the next start.
    pub async fn restore(&self) -> Result<bool, AuthError> {
        let mut tokens = self.tokens.lock().await;
        if tokens.refresh_token.is_some() {
            return Ok(true);
        }
        let Some(stored) = self.store.load()? else {
            return Ok(false);
        };

        tokens.refresh_token = Some(stored);
        match self.access_token(&mut tokens).await {
            Ok(_) => {
                self.set_state(AuthState::SignedIn);
                Ok(true)
            }
            Err(error) => {
                // A rejected sign-in is forgotten already. After another
                // failure the token stays in the store only.
                self.drop_tokens(&mut tokens);
                Err(error)
            }
        }
    }

    /// Returns a valid token for the Xbox web API.
    pub async fn web_token(&self) -> Result<XboxToken, AuthError> {
        let mut tokens = self.tokens.lock().await;
        self.xsts_token(&mut tokens, RelyingParty::Web).await
    }

    /// Returns a valid token for the store's service of what the account
    /// owns.
    pub async fn licensing_token(&self) -> Result<XboxToken, AuthError> {
        let mut tokens = self.tokens.lock().await;
        self.xsts_token(&mut tokens, RelyingParty::Licensing).await
    }

    /// Returns a valid token for the streaming API of `offering`. Each
    /// offering has a token of its own.
    pub async fn streaming_token(&self, offering: Offering) -> Result<StreamingToken, AuthError> {
        let mut tokens = self.tokens.lock().await;
        if let Some(held) = tokens.streaming(offering)
            && self.is_valid(held.expires_at)
        {
            return Ok(held.value.clone());
        }

        let gssv = self.xsts_token(&mut tokens, RelyingParty::Gssv).await?;
        let streaming = self.client.request_streaming_token(&gssv, offering).await?;
        if offering == Offering::Cloud {
            let names = streaming.regions.iter().map(|region| region.name.clone());
            self.set_cloud_regions(names.collect());
        }
        *tokens.streaming_mut(offering) = Some(Expiring {
            expires_at: self.expiry_after(streaming.expires_in),
            value: streaming.clone(),
        });
        Ok(streaming)
    }

    /// The names of the regions that Xbox Cloud Gaming offered with the last
    /// token, in its order (#238). Empty before the first one, and after a
    /// sign-out.
    pub fn cloud_regions(&self) -> Vec<String> {
        self.cloud_regions
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn set_cloud_regions(&self, names: Vec<String>) {
        *self
            .cloud_regions
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = names;
    }

    /// Requests a new MSAL token. It is never held: it is short-lived and
    /// used once, at a session start.
    pub async fn msal_token(&self) -> Result<MsalToken, AuthError> {
        let tokens = self.tokens.lock().await;
        let refresh_token = tokens
            .refresh_token
            .as_ref()
            .ok_or(AuthError::NotSignedIn)?;
        self.client.request_msal_token(refresh_token).await
    }

    async fn poll_and_save<S, F>(&self, code: &DeviceCode, sleep: S) -> Result<(), AuthError>
    where
        S: Fn(Duration) -> F,
        F: Future<Output = ()>,
    {
        let microsoft = self.client.poll_device_code(code, sleep).await?;

        let mut tokens = self.tokens.lock().await;
        // A sign-in that cannot be saved fails: the user expects to stay
        // signed in at the next start.
        self.store.save(&microsoft.refresh_token)?;
        *tokens = Tokens::default();
        self.set_cloud_regions(Vec::new());
        self.set_identity(None);
        self.keep_microsoft_tokens(&mut tokens, microsoft);
        Ok(())
    }

    async fn xsts_token(
        &self,
        tokens: &mut Tokens,
        relying_party: RelyingParty,
    ) -> Result<XboxToken, AuthError> {
        let held = match relying_party {
            RelyingParty::Web => &tokens.web,
            RelyingParty::Gssv => &tokens.gssv,
            RelyingParty::Licensing => &tokens.licensing,
        };
        if let Some(held) = held
            && self.is_valid(held.not_after)
        {
            return Ok(held.clone());
        }

        let user = self.user_token(tokens).await?;
        let xsts = self.client.request_xsts_token(&user, relying_party).await?;
        let slot = match relying_party {
            RelyingParty::Web => &mut tokens.web,
            RelyingParty::Gssv => &mut tokens.gssv,
            RelyingParty::Licensing => &mut tokens.licensing,
        };
        *slot = Some(xsts.clone());
        if let (RelyingParty::Web, Some(xuid)) = (relying_party, &xsts.xuid) {
            self.set_identity(Some(Identity {
                xuid: xuid.clone(),
                gamertag: xsts.gamertag.clone(),
            }));
        }
        Ok(xsts)
    }

    async fn user_token(&self, tokens: &mut Tokens) -> Result<XboxToken, AuthError> {
        if let Some(held) = &tokens.user
            && self.is_valid(held.not_after)
        {
            return Ok(held.clone());
        }

        let access_token = self.access_token(tokens).await?;
        let user = self.client.request_xbox_user_token(&access_token).await?;
        tokens.user = Some(user.clone());
        Ok(user)
    }

    async fn access_token(&self, tokens: &mut Tokens) -> Result<Secret, AuthError> {
        if let Some(held) = &tokens.access
            && self.is_valid(held.expires_at)
        {
            return Ok(held.value.clone());
        }

        let refresh_token = tokens.refresh_token.clone().ok_or(AuthError::NotSignedIn)?;
        match self.client.refresh_microsoft_tokens(&refresh_token).await {
            Ok(microsoft) => {
                if microsoft.refresh_token.expose() != refresh_token.expose()
                    && let Err(error) = self.store.save(&microsoft.refresh_token)
                {
                    // The session still works with the token in memory.
                    // Only the next start is affected.
                    tracing::warn!(%error, "the new refresh token could not be saved");
                }
                let access_token = microsoft.access_token.clone();
                self.keep_microsoft_tokens(tokens, microsoft);
                Ok(access_token)
            }
            Err(error @ AuthError::RefreshRejected { .. }) => {
                // The refresh token no longer works, so nothing derived
                // from it can be renewed.
                self.forget_sign_in(tokens);
                Err(error)
            }
            Err(error) => Err(error),
        }
    }

    /// Signs out after a service has shown that the sign-in no longer
    /// works. The caller already returns that failure, so a stored token
    /// that cannot be deleted is logged only.
    fn forget_sign_in(&self, tokens: &mut Tokens) {
        if let Err(error) = self.drop_sign_in(tokens) {
            tracing::warn!(%error, "the stored refresh token could not be deleted");
        }
    }

    /// Drops every token, reports `SignedOut` and deletes the stored
    /// refresh token. The first two happen even when the deletion fails.
    fn drop_sign_in(&self, tokens: &mut Tokens) -> Result<(), StoreError> {
        self.drop_tokens(tokens);
        self.store.delete()
    }

    fn drop_tokens(&self, tokens: &mut Tokens) {
        *tokens = Tokens::default();
        self.set_cloud_regions(Vec::new());
        self.set_identity(None);
        self.set_state(AuthState::SignedOut);
    }

    fn keep_microsoft_tokens(&self, tokens: &mut Tokens, microsoft: MicrosoftTokens) {
        tokens.access = Some(Expiring {
            expires_at: self.expiry_after(microsoft.expires_in),
            value: microsoft.access_token,
        });
        tokens.refresh_token = Some(microsoft.refresh_token);
    }

    fn now(&self) -> SystemTime {
        (self.clock)()
    }

    fn is_valid(&self, expires_at: SystemTime) -> bool {
        self.now()
            .checked_add(EXPIRY_MARGIN)
            .is_some_and(|latest_use| latest_use < expires_at)
    }

    /// A lifetime too long to represent gives a token that counts as
    /// expired, so the next call requests a new one.
    fn expiry_after(&self, lifetime: Duration) -> SystemTime {
        let now = self.now();
        now.checked_add(lifetime).unwrap_or(now)
    }

    fn set_state(&self, state: AuthState) {
        *self.state.lock().unwrap_or_else(PoisonError::into_inner) = state;
    }
}
