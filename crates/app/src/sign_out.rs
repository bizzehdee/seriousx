//! The `sign-out` subcommand.

use std::io::{self, Write};

use crate::accounts::{Accounts, AccountsError};

/// The sign-out failed.
#[derive(Debug, thiserror::Error)]
pub enum SignOutError {
    /// The stored sign-in could not be deleted. It is still stored.
    #[error("the stored sign-in could not be deleted")]
    Accounts(#[from] AccountsError),
    /// The result could not be written to the output.
    #[error("the output could not be written")]
    Output(#[from] io::Error),
}

/// Deletes the stored sign-in of the account in use, and what is kept of
/// it.
///
/// Needs no configuration and no network, so that it works when either is
/// missing. Deleting nothing is not an error.
pub fn sign_out(accounts: &mut Accounts, out: &mut impl Write) -> Result<(), SignOutError> {
    let others = accounts.all().len() > 1;
    let used = accounts.current().clone();
    accounts.sign_out(&used)?;
    if others {
        writeln!(out, "Signed out. The accounts that are left:")?;
        accounts.write(out)?;
    } else {
        writeln!(
            out,
            "Signed out. No sign-in is stored. The next sign-in needs a code."
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{accounts, state_file::tests::NewFolder};

    fn said(accounts: &mut Accounts) -> String {
        let mut output = Vec::new();
        sign_out(accounts, &mut output).unwrap();
        String::from_utf8(output).unwrap()
    }

    #[test]
    fn the_account_in_use_goes_and_the_output_says_what_is_left() {
        let folder = NewFolder::new("sign-out");
        let mut accounts = accounts::tests::two(&folder);

        assert_eq!(
            said(&mut accounts),
            "Signed out. The accounts that are left:\n* One\n"
        );
        assert_eq!(
            said(&mut accounts),
            "Signed out. No sign-in is stored. The next sign-in needs a code.\n"
        );
    }

    #[test]
    fn a_failed_deletion_is_an_error_and_prints_nothing() {
        let folder = NewFolder::new("sign-out-failed");
        let mut accounts = accounts::tests::two_that_stay(&folder);
        let mut output = Vec::new();

        let result = sign_out(&mut accounts, &mut output);

        assert!(
            matches!(result, Err(SignOutError::Accounts(_))),
            "{result:?}"
        );
        assert!(output.is_empty());
    }
}
