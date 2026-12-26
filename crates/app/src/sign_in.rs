//! The sign-in sequence of the `sign-in` subcommand.

use std::{
    future::Future,
    io::{self, Write},
    time::{Duration, SystemTime},
};

use seriousx_auth::{AuthError, Offering, TokenManager};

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

/// Signs in and prints when the tokens expire.
///
/// Uses the stored sign-in when there is one that works, and asks for a
/// device code otherwise. Prints the address and the code the user needs,
/// and never a token. `sleep`, `now` and `out` are parameters so that a test
/// needs no wait, no real clock and no terminal.
pub async fn sign_in<S, F>(
    manager: &TokenManager,
    sleep: S,
    now: impl Fn() -> SystemTime,
    out: &mut impl Write,
) -> Result<(), SignInError>
where
    S: Fn(Duration) -> F,
    F: Future<Output = ()>,
{
    let restored = match manager.restore().await {
        Ok(restored) => restored,
        Err(AuthError::RefreshRejected { .. }) => {
            writeln!(out, "The stored sign-in no longer works.")?;
            false
        }
        Err(error) => return Err(error.into()),
    };

    if restored {
        writeln!(out, "Signed in with the stored sign-in. No code is needed.")?;
    } else {
        sign_in_with_device_code(manager, sleep, &now, out).await?;
        writeln!(out)?;
        writeln!(
            out,
            "Signed in. The sign-in is stored in the credential store of the system."
        )?;
    }

    let web = manager.web_token().await?;
    // The streaming token may be a held one, whose lifetime began earlier.
    // Here it is new: nothing has requested one since the manager was made.
    let streaming = manager.streaming_token(Offering::Home).await?;
    let streaming_expiry = now().checked_add(streaming.expires_in);

    writeln!(out, "Each token expires at:")?;
    for (name, expiry) in [
        ("Web token", Some(web.not_after)),
        ("Streaming token", streaming_expiry),
    ] {
        writeln!(out, "  {name:<17}{}", show(expiry))?;
    }
    writeln!(
        out,
        "Streaming regions: {}. Default region: {}.",
        streaming.regions.len(),
        streaming
            .default_region()
            .map_or("none", |region| region.name.as_str())
    )?;
    Ok(())
}

async fn sign_in_with_device_code<S, F>(
    manager: &TokenManager,
    sleep: S,
    now: &impl Fn() -> SystemTime,
    out: &mut impl Write,
) -> Result<(), SignInError>
where
    S: Fn(Duration) -> F,
    F: Future<Output = ()>,
{
    let code = manager.start_sign_in().await?;
    writeln!(
        out,
        "To sign in, open {} in a browser on any device and enter the code {}",
        code.verification_uri(),
        code.user_code()
    )?;
    writeln!(
        out,
        "The code works until {}. Waiting for the sign-in.",
        show(now().checked_add(code.expires_in()))
    )?;
    out.flush()?;

    manager.complete_sign_in(&code, sleep).await?;
    Ok(())
}

/// `None` is a lifetime so long that the expiry cannot be represented.
fn show(expiry: Option<SystemTime>) -> String {
    expiry.map_or_else(|| OUT_OF_RANGE.to_owned(), format_utc)
}
