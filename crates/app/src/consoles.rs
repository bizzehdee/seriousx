//! The console list of the `consoles` subcommand.

use std::io::{self, Write};

use seriousx_signalling::{ConsoleList, SignallingClient, SignallingError};

/// The console list could not be shown.
#[derive(Debug, thiserror::Error)]
pub enum ConsolesError {
    /// The request for the list failed.
    #[error("the console list could not be requested")]
    Signalling(#[from] SignallingError),
    /// The list could not be written to the output.
    #[error("the output could not be written")]
    Output(#[from] io::Error),
}

/// Requests the consoles on the account and prints them. Prints no token.
pub async fn list_consoles(
    client: &SignallingClient,
    out: &mut impl Write,
) -> Result<(), ConsolesError> {
    let list = client.consoles().await?;
    write_consoles(&list, out)?;
    Ok(())
}

fn write_consoles(list: &ConsoleList, out: &mut impl Write) -> io::Result<()> {
    if list.consoles.is_empty() {
        writeln!(
            out,
            "The streaming service lists no console for the account."
        )?;
    } else {
        writeln!(out, "Consoles on the account: {}", list.consoles.len())?;
    }
    for console in &list.consoles {
        writeln!(out)?;
        writeln!(out, "{}", console.name())?;
        writeln!(out, "  Server ID    {}", console.server_id())?;
        writeln!(out, "  Type         {}", console.console_type())?;
        writeln!(out, "  Power state  {}", console.power_state())?;
    }
    if list.more_available {
        writeln!(out)?;
        writeln!(
            out,
            "The service has more consoles than it sent. Only these are shown."
        )?;
    }
    Ok(())
}
