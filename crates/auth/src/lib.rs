//! Microsoft device code sign-in, the Xbox token chain and credential storage.

mod client_id;
mod secret;

pub use client_id::{ClientId, InvalidClientId};
pub use secret::{EmptySecret, Secret};
