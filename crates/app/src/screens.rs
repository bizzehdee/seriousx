//! The screens that the window shows before a session.

use crate::stored_sign_in::StoredSignInError;

/// What the window shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum UiScreen {
    /// The stored sign-in is being checked.
    Checking,
    /// The user must sign in. `reason` says why a stored sign-in could not
    /// be used; none when no sign-in is stored.
    SignIn { reason: Option<&'static str> },
    /// The console picker.
    Consoles,
}

/// The screen after the check of the stored sign-in.
pub(crate) fn first_screen(check: &Result<(), StoredSignInError>) -> UiScreen {
    match check {
        Ok(()) => UiScreen::Consoles,
        Err(StoredSignInError::Missing) => UiScreen::SignIn { reason: None },
        Err(StoredSignInError::Rejected) => UiScreen::SignIn {
            reason: Some("The stored sign-in no longer works."),
        },
        Err(StoredSignInError::Auth(_)) => UiScreen::SignIn {
            reason: Some("The stored sign-in could not be used."),
        },
    }
}

/// Draws `screen` over the whole window.
pub(crate) fn show(ui: &mut egui::Ui, screen: &UiScreen) {
    egui::CentralPanel::default().show(ui, |ui| match screen {
        UiScreen::Checking => {
            ui.heading("SeriousX");
            ui.label("Checking the stored sign-in");
        }
        UiScreen::SignIn { reason } => {
            ui.heading("Sign in");
            if let Some(reason) = reason {
                ui.label(*reason);
            }
        }
        UiScreen::Consoles => {
            ui.heading("Consoles");
        }
    });
}

#[cfg(test)]
mod tests {
    use seriousx_auth::AuthError;

    use super::*;

    #[test]
    fn a_stored_sign_in_that_works_leads_to_the_consoles() {
        assert_eq!(first_screen(&Ok(())), UiScreen::Consoles);
    }

    #[test]
    fn no_stored_sign_in_leads_to_the_sign_in_screen_without_a_reason() {
        assert_eq!(
            first_screen(&Err(StoredSignInError::Missing)),
            UiScreen::SignIn { reason: None }
        );
    }

    #[test]
    fn a_rejected_or_unusable_sign_in_leads_to_the_sign_in_screen_with_its_reason() {
        let rejected = first_screen(&Err(StoredSignInError::Rejected));
        let unusable = first_screen(&Err(StoredSignInError::Auth(AuthError::NotSignedIn)));

        assert_eq!(
            rejected,
            UiScreen::SignIn {
                reason: Some("The stored sign-in no longer works.")
            }
        );
        assert_eq!(
            unusable,
            UiScreen::SignIn {
                reason: Some("The stored sign-in could not be used.")
            }
        );
    }
}
