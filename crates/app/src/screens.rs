//! The screens that the window shows before a session, and the steps that
//! lead from one to the next.

use std::time::{Duration, SystemTime};

use seriousx_auth::{AuthError, AuthState};

use crate::{platform_output::is_openable, stored_sign_in::StoredSignInError};

/// How large the sign-in code is drawn, in points: readable from across a
/// room.
const CODE_SIZE: f32 = 48.0;

/// What the window shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum UiScreen {
    /// The stored sign-in is being checked.
    Checking,
    /// The user must sign in.
    SignIn {
        /// Why a stored sign-in could not be used; none when none is stored.
        note: Option<&'static str>,
        stage: SignInStage,
    },
    /// The console picker.
    Consoles,
}

/// How far the sign-in has gone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SignInStage {
    /// A code is being requested.
    Requesting,
    /// The user is to enter the code; the address and the code come from
    /// the sign-in state.
    Waiting,
    /// The sign-in failed, for this reason.
    Failed(&'static str),
}

/// The work that a screen needs next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Job {
    /// Ask Microsoft for a sign-in code.
    RequestCode,
    /// Wait until the user has entered the code.
    WaitForUser,
}

/// What the user did on a screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Action {
    /// Asked for a new sign-in code.
    NewCode,
}

/// The screen and the job after the check of the stored sign-in.
pub(crate) fn after_check(check: &Result<(), StoredSignInError>) -> (UiScreen, Option<Job>) {
    let note = match check {
        Ok(()) => return (UiScreen::Consoles, None),
        Err(StoredSignInError::Missing) => None,
        Err(StoredSignInError::Rejected) => Some("The stored sign-in no longer works."),
        Err(StoredSignInError::Auth(_)) => Some("The stored sign-in could not be used."),
    };
    requesting(note)
}

/// The screen and the job after a code was requested.
pub(crate) fn after_request<T>(
    note: Option<&'static str>,
    result: &Result<T, AuthError>,
) -> (UiScreen, Option<Job>) {
    match result {
        Ok(_) => (
            UiScreen::SignIn {
                note,
                stage: SignInStage::Waiting,
            },
            Some(Job::WaitForUser),
        ),
        Err(error) => (failed(note, error), None),
    }
}

/// The screen after the wait for the user.
pub(crate) fn after_wait(note: Option<&'static str>, result: &Result<(), AuthError>) -> UiScreen {
    match result {
        Ok(()) => UiScreen::Consoles,
        Err(error) => failed(note, error),
    }
}

/// The screen and the job after `action` on `screen`.
pub(crate) fn after_action(screen: &UiScreen, action: Action) -> (UiScreen, Option<Job>) {
    match (screen, action) {
        (
            UiScreen::SignIn {
                note,
                stage: SignInStage::Failed(_),
            },
            Action::NewCode,
        ) => requesting(*note),
        _ => (screen.clone(), None),
    }
}

fn requesting(note: Option<&'static str>) -> (UiScreen, Option<Job>) {
    (
        UiScreen::SignIn {
            note,
            stage: SignInStage::Requesting,
        },
        Some(Job::RequestCode),
    )
}

fn failed(note: Option<&'static str>, error: &AuthError) -> UiScreen {
    UiScreen::SignIn {
        note,
        stage: SignInStage::Failed(failure_reason(error)),
    }
}

/// The reason shown when the sign-in fails.
pub(crate) fn failure_reason(error: &AuthError) -> &'static str {
    match error {
        AuthError::SignInExpired => "The code expired before the sign-in.",
        AuthError::SignInDeclined => "The sign-in was declined.",
        AuthError::Transport { .. } => "Microsoft could not be reached.",
        _ => "The sign-in failed.",
    }
}

/// How long the code still works, in words.
pub(crate) fn minutes_left(expires_at: SystemTime, now: SystemTime) -> String {
    let left = expires_at.duration_since(now).unwrap_or(Duration::ZERO);
    let minutes = left.as_secs() / 60;
    match minutes {
        0 => "The code works for less than a minute.".to_owned(),
        1 => "The code works for 1 more minute.".to_owned(),
        _ => format!("The code works for {minutes} more minutes."),
    }
}

/// Draws `screen` over the whole window. `auth` is the sign-in state, for
/// the address and the code. Gives what the user did, if anything.
pub(crate) fn show(ui: &mut egui::Ui, screen: &UiScreen, auth: &AuthState) -> Option<Action> {
    let mut action = None;
    egui::CentralPanel::default().show(ui, |ui| match screen {
        UiScreen::Checking => {
            ui.heading("SeriousX");
            ui.label("Checking the stored sign-in");
        }
        UiScreen::SignIn { note, stage } => {
            ui.heading("Sign in");
            if let Some(note) = note {
                ui.label(*note);
            }
            ui.add_space(12.0);
            action = show_sign_in(ui, *stage, auth);
        }
        UiScreen::Consoles => {
            ui.heading("Consoles");
        }
    });
    action
}

fn show_sign_in(ui: &mut egui::Ui, stage: SignInStage, auth: &AuthState) -> Option<Action> {
    match (stage, auth) {
        (
            SignInStage::Waiting,
            AuthState::AwaitingUser {
                url,
                code,
                expires_at,
            },
        ) => {
            ui.label("On a phone or computer, open");
            let address = egui::RichText::new(url).size(CODE_SIZE / 2.0).strong();
            if is_openable(url) {
                ui.hyperlink_to(address, url);
            } else {
                ui.label(address);
            }
            ui.label("and enter the code");
            ui.label(egui::RichText::new(code).size(CODE_SIZE).strong());
            copy_button(ui, code);
            ui.add_space(12.0);
            ui.label(minutes_left(*expires_at, SystemTime::now()));
            ui.label("Waiting for the sign-in.");
            None
        }
        (SignInStage::Failed(reason), _) => {
            ui.label(reason);
            ui.add_space(12.0);
            ui.button("Get a new code")
                .clicked()
                .then_some(Action::NewCode)
        }
        _ => {
            ui.label("Asking Microsoft for a sign-in code");
            None
        }
    }
}

/// A button that copies `code`, and reads "Copied" once that code is
/// copied.
fn copy_button(ui: &mut egui::Ui, code: &str) {
    let id = egui::Id::unique("copied sign-in code");
    let copied = ui.data(|data| data.get_temp::<String>(id)).as_deref() == Some(code);
    let label = if copied { "Copied" } else { "Copy the code" };
    if ui.button(label).clicked() {
        ui.copy_text(code.to_owned());
        ui.data_mut(|data| data.insert_temp(id, code.to_owned()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const REJECTED: &str = "The stored sign-in no longer works.";

    fn sign_in(note: Option<&'static str>, stage: SignInStage) -> UiScreen {
        UiScreen::SignIn { note, stage }
    }

    #[test]
    fn a_stored_sign_in_that_works_leads_to_the_consoles() {
        assert_eq!(after_check(&Ok(())), (UiScreen::Consoles, None));
    }

    #[test]
    fn without_a_working_stored_sign_in_a_code_is_requested_at_once() {
        let requesting = |note| {
            (
                sign_in(note, SignInStage::Requesting),
                Some(Job::RequestCode),
            )
        };

        assert_eq!(
            after_check(&Err(StoredSignInError::Missing)),
            requesting(None)
        );
        assert_eq!(
            after_check(&Err(StoredSignInError::Rejected)),
            requesting(Some(REJECTED))
        );
        assert_eq!(
            after_check(&Err(StoredSignInError::Auth(AuthError::NotSignedIn))),
            requesting(Some("The stored sign-in could not be used."))
        );
    }

    #[test]
    fn a_code_leads_to_the_wait_and_keeps_the_note() {
        assert_eq!(
            after_request(Some(REJECTED), &Ok(())),
            (
                sign_in(Some(REJECTED), SignInStage::Waiting),
                Some(Job::WaitForUser)
            )
        );
    }

    #[test]
    fn a_failed_request_shows_its_reason_and_starts_nothing() {
        assert_eq!(
            after_request::<()>(None, &Err(AuthError::SignInDeclined)),
            (
                sign_in(None, SignInStage::Failed("The sign-in was declined.")),
                None
            )
        );
    }

    #[test]
    fn a_sign_in_leads_to_the_consoles_and_a_failure_to_its_reason() {
        assert_eq!(after_wait(None, &Ok(())), UiScreen::Consoles);
        assert_eq!(
            after_wait(None, &Err(AuthError::SignInExpired)),
            sign_in(
                None,
                SignInStage::Failed("The code expired before the sign-in.")
            )
        );
    }

    #[test]
    fn a_new_code_is_requested_only_from_a_failed_sign_in() {
        let failed = sign_in(Some(REJECTED), SignInStage::Failed("The sign-in failed."));
        let waiting = sign_in(None, SignInStage::Waiting);

        assert_eq!(
            after_action(&failed, Action::NewCode),
            (
                sign_in(Some(REJECTED), SignInStage::Requesting),
                Some(Job::RequestCode)
            )
        );
        assert_eq!(after_action(&waiting, Action::NewCode), (waiting, None));
    }

    #[test]
    fn a_request_that_never_reached_microsoft_says_so() {
        // A malformed address fails before any network use.
        let source = reqwest::Client::new()
            .get("http://[::1")
            .build()
            .expect_err("the address is malformed");
        let error = AuthError::Transport {
            service: seriousx_auth::Service::MicrosoftLogin,
            source,
        };

        assert_eq!(failure_reason(&error), "Microsoft could not be reached.");
    }

    #[test]
    fn other_failures_have_a_general_reason() {
        assert_eq!(
            failure_reason(&AuthError::Unauthorized),
            "The sign-in failed."
        );
    }

    #[test]
    fn the_minutes_left_are_counted_down_to_less_than_one() {
        let now = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000);
        let at = |seconds| minutes_left(now + Duration::from_secs(seconds), now);

        assert_eq!(at(900), "The code works for 15 more minutes.");
        assert_eq!(at(119), "The code works for 1 more minute.");
        assert_eq!(at(59), "The code works for less than a minute.");
        assert_eq!(
            minutes_left(now, now + Duration::from_secs(5)),
            "The code works for less than a minute."
        );
    }
}
