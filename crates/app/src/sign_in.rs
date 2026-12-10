//! The sign-in sequence of the `sign-in` subcommand.

use std::{
    future::Future,
    io::{self, Write},
    time::{Duration, SystemTime},
};

use seriousx_auth::{AuthClient, AuthError, RelyingParty};

use crate::utc_time::{OUT_OF_RANGE, format_utc};

/// The sign-in sequence failed.
#[derive(Debug, thiserror::Error)]
pub enum SignInError {
    /// A request of the sign-in chain failed.
    #[error("the sign-in failed")]
    Auth(#[from] AuthError),
    /// The result could not be written to the output.
    #[error("the output could not be written")]
    Output(#[from] io::Error),
}

/// Signs in with a device code and prints when each token expires.
///
/// Prints the address and the code the user needs, and never a token.
/// `sleep`, `now` and `out` are parameters so that a test needs no wait,
/// no real clock and no terminal.
pub async fn sign_in<S, F>(
    client: &AuthClient,
    sleep: S,
    now: impl Fn() -> SystemTime,
    out: &mut impl Write,
) -> Result<(), SignInError>
where
    S: Fn(Duration) -> F,
    F: Future<Output = ()>,
{
    let expiry_after = |lifetime: Duration| now().checked_add(lifetime);

    let code = client.request_device_code().await?;
    writeln!(
        out,
        "To sign in, open {} in a browser on any device and enter the code {}",
        code.verification_uri(),
        code.user_code()
    )?;
    writeln!(
        out,
        "The code works until {}. Waiting for the sign-in.",
        show(expiry_after(code.expires_in()))
    )?;
    out.flush()?;

    let microsoft = client.poll_device_code(&code, sleep).await?;
    let microsoft_expiry = expiry_after(microsoft.expires_in);
    let user = client
        .request_xbox_user_token(&microsoft.access_token)
        .await?;
    let web = client.request_xsts_token(&user, RelyingParty::Web).await?;
    let gssv = client.request_xsts_token(&user, RelyingParty::Gssv).await?;
    let streaming = client.request_streaming_token(&gssv).await?;
    let streaming_expiry = expiry_after(streaming.expires_in);

    writeln!(out)?;
    writeln!(out, "Signed in. Each token expires at:")?;
    for (name, expiry) in [
        ("Microsoft access token", microsoft_expiry),
        ("Xbox user token", Some(user.not_after)),
        ("Web token", Some(web.not_after)),
        ("Streaming XSTS token", Some(gssv.not_after)),
        ("Streaming token", streaming_expiry),
    ] {
        writeln!(out, "  {name:<24}{}", show(expiry))?;
    }
    writeln!(
        out,
        "Streaming regions: {}. Default region: {}.",
        streaming.regions.len(),
        streaming
            .default_region()
            .map_or("none", |region| region.name.as_str())
    )?;
    writeln!(
        out,
        "No token was stored. The next start must sign in again."
    )?;
    Ok(())
}

/// `None` is a lifetime so long that the expiry cannot be represented.
fn show(expiry: Option<SystemTime>) -> String {
    expiry.map_or_else(|| OUT_OF_RANGE.to_owned(), format_utc)
}
