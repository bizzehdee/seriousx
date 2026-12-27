//! Failures of the sign-in requests.

use std::fmt;

use serde_json::error::Category;

use crate::credential_store::StoreError;

/// The service that a request was sent to, for error messages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Service {
    /// The Microsoft identity platform.
    MicrosoftLogin,
    /// The Microsoft account service that issues the MSAL token.
    MicrosoftLive,
    /// The service that issues Xbox user tokens.
    XboxUserAuth,
    /// The service that issues XSTS tokens.
    XboxXsts,
    /// The xHome streaming service.
    XhomeStreaming,
    /// Xbox Cloud Gaming's streaming service, for the games of Game Pass and
    /// those the account owns (#234).
    XcloudStreaming,
    /// Xbox Cloud Gaming's streaming service, for an account that may play
    /// only its free games (#234).
    XcloudFreeStreaming,
    /// Xbox Live's title service, which names titles.
    XboxTitleHub,
    /// Xbox Live's console command service, which turns a console off
    /// (#211) and lists and launches its games (#212).
    XboxConsoleCommands,
    /// Microsoft's store image server, which has the games' art (#212).
    XboxStoreImages,
    /// Microsoft's public store catalogue, which names the art of games that
    /// the title service has none for (#240).
    MicrosoftStoreCatalog,
    /// The public Game Pass catalogue, which names the cloud's games (#236).
    GamePassCatalog,
    /// Xbox Live's achievements service (#249).
    XboxAchievements,
    /// Xbox Live's statistics service, which has the time played (#249).
    XboxUserStats,
    /// Xbox Live's image server, which has the achievements' icons (#249).
    XboxLiveImages,
    /// Xbox Live's service of the user's friends (#250).
    XboxPeopleHub,
    /// Xbox Live's service of the captures that consoles uploaded (#266).
    XboxMediaHub,
    /// The store's service of what an account owns (#252).
    XboxCollections,
    /// GitHub, which has the client's releases (#218).
    GitHub,
}

impl fmt::Display for Service {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Service::MicrosoftLogin => "the Microsoft sign-in service",
            Service::MicrosoftLive => "the Microsoft account service",
            Service::XboxUserAuth => "the Xbox user token service",
            Service::XboxXsts => "the Xbox XSTS service",
            Service::XhomeStreaming => "the Xbox streaming service",
            Service::XcloudStreaming => "Xbox Cloud Gaming",
            Service::XcloudFreeStreaming => "Xbox Cloud Gaming's service for free games",
            Service::XboxTitleHub => "the Xbox title service",
            Service::XboxConsoleCommands => "the Xbox console command service",
            Service::XboxStoreImages => "the Microsoft store image service",
            Service::MicrosoftStoreCatalog => "the Microsoft store catalogue",
            Service::GamePassCatalog => "the Game Pass catalogue",
            Service::XboxAchievements => "the Xbox achievements service",
            Service::XboxUserStats => "the Xbox statistics service",
            Service::XboxLiveImages => "the Xbox image service",
            Service::XboxPeopleHub => "the Xbox friends service",
            Service::XboxMediaHub => "the Xbox captures service",
            Service::XboxCollections => "the store's collections service",
            Service::GitHub => "GitHub",
        })
    }
}

/// A sign-in request failed.
///
/// No variant holds a response body or a request URL, because either can
/// hold a token.
#[derive(Debug, thiserror::Error)]
pub enum AuthError {
    /// The HTTP client could not be built.
    #[error("the HTTP client could not be created")]
    ClientSetup(#[source] reqwest::Error),
    /// The request did not complete.
    #[error("the request to {service} failed")]
    Transport {
        /// The service that was called.
        service: Service,
        /// The transport failure, with its URL removed.
        #[source]
        source: reqwest::Error,
    },
    /// The service answered with a status the client does not handle.
    #[error("{service} answered with HTTP status {status}")]
    UnexpectedStatus {
        /// The service that was called.
        service: Service,
        /// The HTTP status code.
        status: u16,
    },
    /// The response body is larger than the limit.
    #[error("the response from {service} is larger than {limit} bytes")]
    ResponseTooLarge {
        /// The service that was called.
        service: Service,
        /// The largest body read.
        limit: usize,
    },
    /// The response body is not the JSON the client expects.
    #[error(
        "the response from {service} is not valid ({category:?} error at line {line}, column {column})"
    )]
    InvalidResponse {
        /// The service that was called.
        service: Service,
        /// The kind of decoding failure.
        category: Category,
        /// The line of the failure in the body.
        line: usize,
        /// The column of the failure in the body.
        column: usize,
    },
    /// A field of the response holds a value the client does not accept.
    #[error("the response from {service} holds a value that is not accepted: {field}")]
    InvalidField {
        /// The service that was called.
        service: Service,
        /// The name of the field.
        field: &'static str,
    },
    /// The user declined the sign-in.
    #[error("the user declined the sign-in")]
    SignInDeclined,
    /// The device code expired before the user signed in.
    #[error("the sign-in code expired before the user signed in")]
    SignInExpired,
    /// No refresh token is held, so the user must sign in first.
    #[error("the user is not signed in")]
    NotSignedIn,
    /// The refresh token no longer works, so the user must sign in again.
    #[error("Microsoft rejected the stored sign-in with the error code {code}")]
    RefreshRejected {
        /// The OAuth error code, or `unrecognised`.
        code: String,
    },
    /// A service rejected a token again after the tokens were refreshed.
    #[error("the service rejected the sign-in after a refresh")]
    Unauthorized,
    /// The refresh token could not be saved or loaded.
    #[error("the refresh token could not be stored")]
    Store(#[from] StoreError),
    /// The service rejected the sign-in with an OAuth error code.
    #[error("Microsoft rejected the sign-in with the error code {code}")]
    SignInRejected {
        /// The OAuth error code, or `unrecognised` when the service sent a
        /// value that is not a plain error code.
        code: String,
    },
}
