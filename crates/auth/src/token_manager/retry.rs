//! Requests that a service may reject with HTTP 401.

use std::future::Future;

use super::{TokenManager, Tokens};
use crate::{
    error::AuthError,
    secret::Secret,
    streaming::{Offering, StreamingToken},
    xbox::XboxToken,
};

/// What a caller's request reports back to the manager.
#[derive(Debug, PartialEq, Eq)]
pub enum CallOutcome<T> {
    /// The service accepted the token. The value is the caller's result,
    /// which can itself be an error of the caller.
    Done(T),
    /// The service answered HTTP 401.
    Unauthorized,
}

impl TokenManager {
    /// Runs `call` with a valid web token. After an HTTP 401 it refreshes
    /// the tokens one time and runs `call` one more time. After a second
    /// HTTP 401 it signs out and returns [`AuthError::Unauthorized`].
    pub async fn call_with_web_token<T, F, Fut>(&self, call: F) -> Result<T, AuthError>
    where
        F: Fn(XboxToken) -> Fut,
        Fut: Future<Output = CallOutcome<T>>,
    {
        let token = self.web_token().await?;
        let rejected = token.token.clone();
        if let CallOutcome::Done(value) = call(token).await {
            return Ok(value);
        }

        self.drop_derived_tokens(&rejected, |tokens| {
            tokens.web.as_ref().map(|held| &held.token)
        })
        .await;
        let token = self.web_token().await?;
        self.accept_or_sign_out(call(token).await).await
    }

    /// Runs `call` with a valid streaming token of `offering`, with the same
    /// handling of HTTP 401 as [`TokenManager::call_with_web_token`].
    ///
    /// Only the console's service can end the sign-in: a cloud token that is
    /// rejected twice is forgotten, and the consoles still work.
    pub async fn call_with_streaming_token<T, F, Fut>(
        &self,
        offering: Offering,
        call: F,
    ) -> Result<T, AuthError>
    where
        F: Fn(StreamingToken) -> Fut,
        Fut: Future<Output = CallOutcome<T>>,
    {
        let token = self.streaming_token(offering).await?;
        let rejected = token.token.clone();
        if let CallOutcome::Done(value) = call(token).await {
            return Ok(value);
        }

        match offering {
            Offering::Home => {
                self.drop_derived_tokens(&rejected, |tokens| {
                    tokens.streaming.as_ref().map(|held| &held.value.token)
                })
                .await;
            }
            Offering::Cloud => self.drop_cloud_chain(&rejected).await,
        }
        let token = self.streaming_token(offering).await?;
        let rejected = token.token.clone();
        match (offering, call(token).await) {
            (Offering::Cloud, CallOutcome::Unauthorized) => {
                self.drop_cloud_chain(&rejected).await;
                Err(AuthError::Unauthorized)
            }
            (_, outcome) => self.accept_or_sign_out(outcome).await,
        }
    }

    /// Drops the cloud token and the tokens it came from, as
    /// `drop_derived_tokens` does, and keeps the tokens that the consoles
    /// use.
    async fn drop_cloud_chain(&self, rejected: &Secret) {
        let mut tokens = self.tokens.lock().await;
        if tokens
            .cloud
            .as_ref()
            .is_some_and(|held| held.value.token.expose() == rejected.expose())
        {
            let held = std::mem::take(&mut *tokens);
            *tokens = Tokens {
                refresh_token: held.refresh_token,
                web: held.web,
                streaming: held.streaming,
                ..Tokens::default()
            };
        }
    }

    /// Drops every token except the refresh token, so that the next token
    /// comes from a new refresh.
    ///
    /// Nothing is dropped when the rejected token is no longer the held
    /// one: another caller was rejected at the same time and has renewed
    /// the tokens already.
    async fn drop_derived_tokens(&self, rejected: &Secret, held: fn(&Tokens) -> Option<&Secret>) {
        let mut tokens = self.tokens.lock().await;
        if held(&tokens).is_some_and(|held| held.expose() == rejected.expose()) {
            let refresh_token = tokens.refresh_token.take();
            *tokens = Tokens {
                refresh_token,
                ..Tokens::default()
            };
        }
    }

    async fn accept_or_sign_out<T>(&self, outcome: CallOutcome<T>) -> Result<T, AuthError> {
        match outcome {
            CallOutcome::Done(value) => Ok(value),
            CallOutcome::Unauthorized => {
                // New tokens were rejected as well, so the sign-in itself
                // no longer gives access.
                let mut tokens = self.tokens.lock().await;
                self.forget_sign_in(&mut tokens);
                Err(AuthError::Unauthorized)
            }
        }
    }
}
