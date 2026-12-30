//! Microsoft device code sign-in, the Xbox token chain and credential storage.

mod client;
mod client_id;
mod credential_store;
mod device_code;
mod endpoints;
mod error;
#[cfg(unix)]
mod file_store;
mod http;
mod keyring_store;
mod msal;
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
mod portal_secret;
mod refresh;
mod reply_capture;
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
mod sealed_store;
mod secret;
mod state;
mod streaming;
mod timestamp;
mod token_manager;
mod xbox;

pub use client::AuthClient;
pub use client_id::{ClientId, InvalidClientId};
pub use credential_store::{CredentialStore, StoreError};
pub use device_code::{DeviceCode, MicrosoftTokens};
pub use endpoints::{Endpoints, InvalidEndpoint, checked_base_url};
pub use error::{AuthError, Service};
#[cfg(unix)]
pub use file_store::FileStore;
pub use http::{DownloadError, Http, Reply};
pub use keyring_store::KeyringStore;
pub use msal::MsalToken;
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
pub use portal_secret::PortalSecret;
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
pub use sealed_store::SealedStore;
pub use secret::{EmptySecret, Secret};
pub use state::AuthState;
pub use streaming::{Offering, Region, StreamingToken, is_region_name};
pub use token_manager::{CallOutcome, Clock, Identity, TokenManager};
pub use xbox::{RelyingParty, XboxToken};
