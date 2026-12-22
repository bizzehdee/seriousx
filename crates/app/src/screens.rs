//! The screens that the window shows before a session, and the steps that
//! lead from one to the next.

use seriousx_input::{Button, PadInput};

use crate::key_bindings::Binding;
use crate::settings_screen::{self, SettingsAction, SettingsDraft, Target};
use std::time::{Duration, Instant, SystemTime};

use seriousx_auth::{AuthError, AuthState};
use seriousx_signalling::ConsoleList;

use crate::library_view::{LibraryView, Tab};
use crate::{
    config::SessionStart, console_command::CommandError, console_power, loading,
    platform_output::is_openable, stored_sign_in::StoredSignInError,
};

/// The power state the streaming service gives a console that is on, the
/// only state in which the picker offers to turn it off (#211).
const POWERED_ON: &str = "On";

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
    /// The user is being signed out.
    SigningOut,
    /// The console picker.
    Consoles {
        /// How the last session ended; none before the first session.
        ended: Option<Ended>,
        stage: PickerStage,
    },
    /// The settings, opened from the picker, which it returns to.
    Settings {
        draft: Box<SettingsDraft>,
        ended: Option<Ended>,
        stage: PickerStage,
    },
}

/// How a session that the picker started ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Ended {
    /// The user ended it.
    ByUser,
    /// It failed, or the console or the streaming service ended it.
    WithReason {
        /// Why, in one sentence.
        reason: &'static str,
        /// The stage that a failed start had reached, and how long it ran.
        stage: Option<String>,
    },
    /// Not a session's end: what became of the request to turn a console
    /// off, in one sentence (#211). Like an end, it keeps the picker from
    /// starting a session by itself.
    Told(&'static str),
}

/// The console picker at `stage`, after a session that ended as `ended`.
pub(crate) fn picker(ended: Option<Ended>, stage: PickerStage) -> UiScreen {
    UiScreen::Consoles { ended, stage }
}

/// A console as the picker shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ConsoleEntry {
    pub(crate) name: String,
    pub(crate) server_id: String,
    pub(crate) power_state: String,
}

/// The consoles of `list`, in its order.
pub(crate) fn entries(list: &ConsoleList) -> Vec<ConsoleEntry> {
    list.consoles
        .iter()
        .map(|console| ConsoleEntry {
            name: console.name().to_owned(),
            server_id: console.server_id().to_owned(),
            power_state: console.power_state().to_owned(),
        })
        .collect()
}

/// How far the console picker has gone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum PickerStage {
    /// The consoles are being asked for.
    Listing,
    /// The user is to choose one of these.
    Choosing(Vec<ConsoleEntry>),
    /// A session is starting, or running, on this console.
    Starting(ConsoleEntry),
    /// This console is being asked to turn off (#211).
    TurningOff(ConsoleEntry),
    /// The consoles could not be listed, for this reason.
    Failed(&'static str),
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
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Job {
    /// Ask Microsoft for a sign-in code.
    RequestCode,
    /// Wait until the user has entered the code.
    WaitForUser,
    /// Ask the streaming service for the consoles on the account.
    ListConsoles,
    /// Start a session on this console and show it, until it ends.
    StartSession(ConsoleEntry),
    /// Drop every token and delete the stored sign-in.
    SignOut,
    /// Ask this console to turn off (#211).
    TurnOff(ConsoleEntry),
    /// Start a session on this console that launches the game of this
    /// product ID once connected, and show it, until it ends (#212).
    StartGame(ConsoleEntry, String),
    /// Ask Xbox Live for the games of the console of this server ID
    /// (#212).
    ListGames(String),
    /// Fetch the art these games lack (#212).
    FetchArt(Vec<crate::console_library::Game>),
}

/// What the user did on a screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Action {
    /// Asked for a new sign-in code.
    NewCode,
    /// Chose the console at this place in the list.
    Choose(usize),
    /// Confirmed that the console at this place turns off (#211).
    TurnOff(usize),
    /// Asked for the consoles again.
    TryAgain,
    /// Confirmed that the user signs out.
    SignOut,
    /// Asked for the settings.
    OpenSettings,
    /// Chose this tab of the main window (#212).
    ShowTab(Tab),
    /// Chose to see the games of the console of this server ID (#212).
    LibraryConsole(String),
    /// Chose to start this game on this console (#212).
    Launch {
        server_id: String,
        product_id: String,
    },
    /// Did this on the settings screen.
    Settings(SettingsAction),
}

/// The note on the sign-in screen when the stored sign-in could not be
/// deleted.
const NOT_DELETED: &str = "The stored sign-in could not be deleted. It is still stored, and the next start signs in with it.";

/// The screen and the job after the sign-out.
pub(crate) fn after_sign_out<E>(result: &Result<(), E>) -> (UiScreen, Option<Job>) {
    requesting(result.as_ref().err().map(|_| NOT_DELETED))
}

/// The console picker, about to ask for the consoles, after a session
/// that ended as `ended`.
fn listing(ended: Option<Ended>) -> (UiScreen, Option<Job>) {
    (picker(ended, PickerStage::Listing), Some(Job::ListConsoles))
}

/// The screen and the job after the consoles were asked for, after a
/// session that ended as `ended`. A session starts without the user only
/// before the first session, as `start` says: on the only console, or on
/// `last`, the server ID of the last console connected, when it is listed.
pub(crate) fn after_list<E>(
    ended: Option<Ended>,
    result: &Result<Vec<ConsoleEntry>, E>,
    start: SessionStart,
    last: Option<&str>,
) -> (UiScreen, Option<Job>) {
    match result {
        Ok(entries) if entries.is_empty() => (
            picker(
                ended,
                PickerStage::Failed("The streaming service lists no console for the account."),
            ),
            None,
        ),
        Ok(entries) => {
            let chosen = match (start, entries.as_slice()) {
                _ if ended.is_some() => None,
                (SessionStart::OnlyConsole, [only]) => Some(only),
                (SessionStart::LastConsole, _) => {
                    last.and_then(|last| entries.iter().find(|entry| entry.server_id == last))
                }
                _ => None,
            };
            match chosen {
                Some(entry) => starting(entry),
                None => (picker(ended, PickerStage::Choosing(entries.clone())), None),
            }
        }
        Err(_) => (
            picker(
                ended,
                PickerStage::Failed("The consoles could not be listed."),
            ),
            None,
        ),
    }
}

/// Whether `screen` shows the consoles, whose states are then asked for
/// again from time to time (#227).
pub(crate) fn shows_consoles(screen: &UiScreen) -> bool {
    matches!(
        screen,
        UiScreen::Consoles {
            stage: PickerStage::Choosing(_),
            ..
        }
    )
}

/// The screen once the consoles shown on `screen` were asked for again and
/// are now `entries` (#227). It starts nothing, and an empty list changes
/// nothing, nor does any list on another screen.
pub(crate) fn after_relist(screen: &UiScreen, entries: Vec<ConsoleEntry>) -> UiScreen {
    match screen {
        UiScreen::Consoles {
            ended,
            stage: PickerStage::Choosing(_),
        } if !entries.is_empty() => picker(ended.clone(), PickerStage::Choosing(entries)),
        _ => screen.clone(),
    }
}

/// The screen and the job after a session ended with the window open, as
/// `ended`.
pub(crate) fn after_session(ended: Ended) -> (UiScreen, Option<Job>) {
    listing(Some(ended))
}

/// The screen and the job after a session on `console` ended as `ended`.
/// When the user ended it, with "End session" or the controller
/// combination, and the setting `turn_off` is on, the console is asked to
/// turn off first (#211).
pub(crate) fn after_session_on(
    console: &ConsoleEntry,
    ended: Ended,
    ended_by_user: bool,
    turn_off: bool,
) -> (UiScreen, Option<Job>) {
    if ended_by_user && turn_off {
        turning_off(console)
    } else {
        after_session(ended)
    }
}

/// The picker asking `entry` to turn off (#211).
pub(crate) fn turning_off(entry: &ConsoleEntry) -> (UiScreen, Option<Job>) {
    (
        picker(None, PickerStage::TurningOff(entry.clone())),
        Some(Job::TurnOff(entry.clone())),
    )
}

/// The picker, about to list the consoles again, with the line that says
/// what became of the request to turn a console off (#211).
pub(crate) fn after_turn_off(result: Result<(), CommandError>) -> (UiScreen, Option<Job>) {
    let line = match result {
        Ok(()) => console_power::ASKED,
        Err(error) => error.turn_off_line(),
    };
    listing(Some(Ended::Told(line)))
}

fn starting(entry: &ConsoleEntry) -> (UiScreen, Option<Job>) {
    (
        picker(None, PickerStage::Starting(entry.clone())),
        Some(Job::StartSession(entry.clone())),
    )
}

/// The screen and the job after the check of the stored sign-in.
pub(crate) fn after_check(check: &Result<(), StoredSignInError>) -> (UiScreen, Option<Job>) {
    let note = match check {
        Ok(()) => return listing(None),
        Err(StoredSignInError::Missing) => None,
        Err(StoredSignInError::Rejected) => Some("The stored sign-in no longer works."),
        Err(StoredSignInError::Auth(AuthError::Transport { .. })) => {
            Some("Microsoft could not be reached, so the stored sign-in could not be checked.")
        }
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

/// The screen and the job after the wait for the user.
pub(crate) fn after_wait(
    note: Option<&'static str>,
    result: &Result<(), AuthError>,
) -> (UiScreen, Option<Job>) {
    match result {
        Ok(()) => listing(None),
        Err(error) => (failed(note, error), None),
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
        (
            UiScreen::Consoles {
                stage: PickerStage::Choosing(entries),
                ..
            },
            Action::Choose(index),
        ) => match entries.get(index) {
            Some(entry) => starting(entry),
            None => (screen.clone(), None),
        },
        (
            UiScreen::Consoles {
                stage: PickerStage::Choosing(entries),
                ..
            },
            Action::Launch {
                server_id,
                product_id,
            },
        ) => match entries.iter().find(|entry| entry.server_id == server_id) {
            Some(entry) => (
                picker(None, PickerStage::Starting(entry.clone())),
                Some(Job::StartGame(entry.clone(), product_id)),
            ),
            None => (screen.clone(), None),
        },
        (
            UiScreen::Consoles {
                stage: PickerStage::Choosing(entries),
                ..
            },
            Action::TurnOff(index),
        ) => match entries.get(index) {
            Some(entry) => turning_off(entry),
            None => (screen.clone(), None),
        },
        (
            UiScreen::Consoles {
                ended,
                stage: PickerStage::Failed(_),
            },
            Action::TryAgain,
        ) => listing(ended.clone()),
        (UiScreen::Consoles { stage, .. }, Action::SignOut)
            if !matches!(stage, PickerStage::Starting(_) | PickerStage::TurningOff(_)) =>
        {
            (UiScreen::SigningOut, Some(Job::SignOut))
        }
        (UiScreen::Settings { ended, stage, .. }, Action::Settings(SettingsAction::Cancel)) => (
            UiScreen::Consoles {
                ended: ended.clone(),
                stage: stage.clone(),
            },
            None,
        ),
        (UiScreen::Settings { .. }, Action::Settings(SettingsAction::Refused(failure))) => {
            (after_save(screen, Err(failure)), None)
        }
        (
            UiScreen::Settings {
                draft,
                ended,
                stage,
            },
            Action::Settings(SettingsAction::CaptureKey(action)),
        ) => (
            UiScreen::Settings {
                draft: Box::new(SettingsDraft {
                    capturing: Some(action),
                    ..(**draft).clone()
                }),
                ended: ended.clone(),
                stage: stage.clone(),
            },
            None,
        ),
        _ => (screen.clone(), None),
    }
}

/// The settings screen with `draft`, opened from the picker on `screen`;
/// any other screen stays.
pub(crate) fn open_settings(screen: &UiScreen, draft: SettingsDraft) -> UiScreen {
    match screen {
        UiScreen::Consoles { ended, stage }
            if !matches!(stage, PickerStage::Starting(_) | PickerStage::TurningOff(_)) =>
        {
            UiScreen::Settings {
                draft: Box::new(draft),
                ended: ended.clone(),
                stage: stage.clone(),
            }
        }
        _ => screen.clone(),
    }
}

/// The screen after setting a binding by pressing it ended with
/// `binding`, or with none when it was cancelled; any other screen stays.
pub(crate) fn after_capture(screen: &UiScreen, binding: Option<Binding>) -> UiScreen {
    match screen {
        UiScreen::Settings {
            draft,
            ended,
            stage,
        } => {
            let mut draft = draft.clone();
            draft.take_binding(binding);
            UiScreen::Settings {
                draft,
                ended: ended.clone(),
                stage: stage.clone(),
            }
        }
        _ => screen.clone(),
    }
}

/// The screen after the controller button `pressed` was read for the
/// remapping on `screen`; none when the controllers could not be read.
/// Any other screen stays.
pub(crate) fn after_press(screen: &UiScreen, pressed: Option<Button>, now: Instant) -> UiScreen {
    match screen {
        UiScreen::Settings {
            draft,
            ended,
            stage,
        } => {
            let mut draft = draft.clone();
            draft.take_press(pressed, now);
            UiScreen::Settings {
                draft,
                ended: ended.clone(),
                stage: stage.clone(),
            }
        }
        _ => screen.clone(),
    }
}

/// The controller whose buttons `screen` reads, if any.
pub(crate) fn read_controller(screen: &UiScreen) -> Option<String> {
    match screen {
        UiScreen::Settings { draft, .. } => draft.read_controller().map(str::to_owned),
        _ => None,
    }
}

/// What a press on `screen` is set to now, while one is waited for.
pub(crate) fn waiting(screen: &UiScreen) -> Option<Target> {
    match screen {
        UiScreen::Settings { draft, .. } => draft.waiting(),
        _ => None,
    }
}

/// Whether `screen` shows a press at `now`, and so is drawn again soon.
pub(crate) fn shows_press(screen: &UiScreen, now: Instant) -> bool {
    matches!(screen, UiScreen::Settings { draft, .. } if draft.shows_press(now))
}

/// Whether `screen` is setting a binding by pressing it.
pub(crate) fn is_capturing(screen: &UiScreen) -> bool {
    matches!(screen, UiScreen::Settings { draft, .. } if draft.capturing.is_some())
}

/// Whether `screen` waits for a key or mouse button for the virtual pad.
pub(crate) fn is_capturing_pad(screen: &UiScreen) -> bool {
    matches!(screen, UiScreen::Settings { draft, .. } if draft.capturing_pad())
}

/// The screen after a key or mouse button was pressed for the virtual pad,
/// or none when the wait was cancelled.
pub(crate) fn after_pad_capture(screen: &UiScreen, input: Option<PadInput>) -> UiScreen {
    match screen {
        UiScreen::Settings {
            draft,
            ended,
            stage,
        } => {
            let mut draft = draft.clone();
            draft.take_pad_input(input);
            UiScreen::Settings {
                draft,
                ended: ended.clone(),
                stage: stage.clone(),
            }
        }
        _ => screen.clone(),
    }
}

/// The screen after the folder chooser gave `path` for the settings on
/// `screen`; any other screen stays.
pub(crate) fn after_pick(screen: &UiScreen, path: &std::path::Path) -> UiScreen {
    match screen {
        UiScreen::Settings {
            draft,
            ended,
            stage,
        } => {
            let mut draft = draft.clone();
            draft.take_folder(path);
            UiScreen::Settings {
                draft,
                ended: ended.clone(),
                stage: stage.clone(),
            }
        }
        _ => screen.clone(),
    }
}

/// The screen after the settings on `screen` were saved, or were not for
/// the reason given: the picker, or the settings with the reason.
pub(crate) fn after_save(screen: &UiScreen, result: Result<(), &'static str>) -> UiScreen {
    match (screen, result) {
        (UiScreen::Settings { ended, stage, .. }, Ok(())) => UiScreen::Consoles {
            ended: ended.clone(),
            stage: stage.clone(),
        },
        (
            UiScreen::Settings {
                draft,
                ended,
                stage,
            },
            Err(failure),
        ) => UiScreen::Settings {
            draft: Box::new(SettingsDraft {
                failure: Some(failure),
                ..(**draft).clone()
            }),
            ended: ended.clone(),
            stage: stage.clone(),
        },
        _ => screen.clone(),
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
/// the address and the code; `battery` is the text of the controller's
/// battery, when it is known, which the picker shows (#217). Gives what the
/// user did, if anything.
pub(crate) fn show(
    ui: &mut egui::Ui,
    screen: &mut UiScreen,
    auth: &AuthState,
    battery: Option<&str>,
    library: &mut LibraryView,
) -> Option<Action> {
    let mut action = None;
    egui::CentralPanel::default().show(ui, |ui| match screen {
        UiScreen::Checking => loading::show(ui, None, &[]),
        UiScreen::Consoles {
            stage: PickerStage::Starting(entry),
            ..
        } => loading::show(ui, Some(&entry.name), &[]),
        UiScreen::SigningOut => {
            ui.heading("SeriousX");
            ui.label("Signing out");
        }
        UiScreen::SignIn { note, stage } => {
            ui.heading("Sign in");
            if let Some(note) = note {
                ui.label(*note);
            }
            ui.add_space(12.0);
            action = show_sign_in(ui, *stage, auth);
        }
        // A session that starts shows the loading screen, above.
        UiScreen::Consoles { ended, stage } => {
            // The buttons share the heading's line, right-aligned, so that
            // nothing below moves them (B22). "Settings" is at the far
            // right, so that the question of "Sign out" opens to its left.
            ui.horizontal(|ui| {
                // The tabs of the main window (#212).
                for (tab, name) in [(Tab::Consoles, "Consoles"), (Tab::Library, "My library")] {
                    let text = egui::RichText::new(name).heading();
                    if ui.selectable_label(library.tab == tab, text).clicked() && library.tab != tab
                    {
                        action = Some(Action::ShowTab(tab));
                    }
                }
                if let Some(battery) = battery {
                    ui.label(battery);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Settings").clicked() {
                        action = Some(Action::OpenSettings);
                    }
                    action = sign_out_control(ui).or(action.take());
                });
            });
            ui.add_space(12.0);
            match ended {
                Some(Ended::WithReason { reason, stage }) => {
                    ui.label(match stage {
                        Some(stage) => format!("{reason} ({stage})"),
                        None => (*reason).to_owned(),
                    });
                    ui.add_space(8.0);
                }
                Some(Ended::Told(line)) => {
                    ui.label(*line);
                    ui.add_space(8.0);
                }
                Some(Ended::ByUser) | None => {}
            }
            action = match stage {
                PickerStage::Choosing(entries) if library.tab == Tab::Library => {
                    library.show(ui, entries)
                }
                _ => show_picker(ui, stage),
            }
            .or(action.take());
        }
        UiScreen::Settings { draft, .. } => action = draft.show(ui).map(Action::Settings),
    });
    action
}

/// A "Sign out" button that asks first, in its place, and gives the
/// action only when the user confirms. The question reads left to right in
/// a right-to-left row too.
fn sign_out_control(ui: &mut egui::Ui) -> Option<Action> {
    let id = egui::Id::unique("sign-out asked");
    let asked = ui.data(|data| data.get_temp::<bool>(id)).unwrap_or(false);
    if !asked {
        if ui.button("Sign out").clicked() {
            ui.data_mut(|data| data.insert_temp(id, true));
        }
        return None;
    }
    let question = "Sign out? The next sign-in needs a code.";
    // Escape, or B on a controller, cancels (#209).
    let escaped = settings_screen::back_pressed(ui);
    let (confirmed, cancelled) = if ui.layout().prefer_right_to_left() {
        let cancelled = ui.button("Cancel").clicked();
        let confirmed = ui.button("Sign out").clicked();
        ui.label(question);
        (confirmed, cancelled)
    } else {
        ui.label(question);
        let confirmed = ui.button("Sign out").clicked();
        (confirmed, ui.button("Cancel").clicked())
    };
    if confirmed || cancelled || escaped {
        ui.data_mut(|data| data.insert_temp(id, false));
    }
    (confirmed && !escaped).then_some(Action::SignOut)
}

fn show_picker(ui: &mut egui::Ui, stage: &PickerStage) -> Option<Action> {
    match stage {
        PickerStage::Listing => {
            ui.label("Asking for the consoles on the account");
            None
        }
        PickerStage::Choosing(entries) => {
            ui.label("Choose a console.");
            ui.add_space(8.0);
            let mut chosen = None;
            for (index, entry) in entries.iter().enumerate() {
                ui.horizontal(|ui| {
                    if ui.button(&entry.name).clicked() {
                        chosen = Some(Action::Choose(index));
                    }
                    ui.label(&entry.power_state);
                    if entry.power_state == POWERED_ON && turn_off_control(ui, entry) {
                        chosen = Some(Action::TurnOff(index));
                    }
                });
            }
            chosen
        }
        // Drawn as the loading screen by `show`.
        PickerStage::Starting(_) => None,
        PickerStage::TurningOff(entry) => {
            ui.label(format!("Asking {} to turn off", entry.name));
            None
        }
        PickerStage::Failed(reason) => {
            ui.label(*reason);
            ui.add_space(12.0);
            ui.button("Try again").clicked().then_some(Action::TryAgain)
        }
    }
}

/// A "Turn off" button in the row of `entry` that asks first, in the row
/// (#211). True when the user confirms. Escape, or B on a controller,
/// cancels. One question shows at a time.
fn turn_off_control(ui: &mut egui::Ui, entry: &ConsoleEntry) -> bool {
    let id = egui::Id::unique("turn-off asked");
    let asked = ui.data(|data| data.get_temp::<String>(id)).as_deref() == Some(&entry.server_id);
    if !asked {
        if ui.button("Turn off").clicked() {
            ui.data_mut(|data| data.insert_temp(id, entry.server_id.clone()));
        }
        return false;
    }
    let escaped = settings_screen::back_pressed(ui);
    ui.label(format!("Turn off {}?", entry.name));
    let confirmed = ui.button("Turn off").clicked() && !escaped;
    let cancelled = ui.button("Cancel").clicked() || escaped;
    if confirmed || cancelled {
        ui.data_mut(|data| data.remove::<String>(id));
    }
    confirmed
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

    /// Runs a frame of the sign-out control with `events`, asked first
    /// when `asked`. Gives its action and whether it is still asked.
    fn sign_out_frame(
        context: &egui::Context,
        asked: bool,
        events: Vec<egui::Event>,
    ) -> (Option<Action>, bool) {
        let id = egui::Id::unique("sign-out asked");
        context.data_mut(|data| data.insert_temp(id, asked));
        let input = egui::RawInput {
            events,
            ..egui::RawInput::default()
        };
        let mut action = None;
        let mut output = context.run_ui(input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| action = sign_out_control(ui));
        });
        output.textures_delta.clear();
        let still = context
            .data(|data| data.get_temp::<bool>(id))
            .unwrap_or(false);
        (action, still)
    }

    /// Runs a frame of the picker choosing among `entries` with `events`.
    /// Gives its action and the texts drawn.
    fn picker_frame(
        context: &egui::Context,
        entries: &[ConsoleEntry],
        events: Vec<egui::Event>,
    ) -> (Option<Action>, Vec<String>) {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280.0, 720.0),
            )),
            events,
            ..egui::RawInput::default()
        };
        let stage = PickerStage::Choosing(entries.to_vec());
        let mut action = None;
        let mut output = context.run_ui(input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| action = show_picker(ui, &stage));
        });
        output.textures_delta.clear();
        let mut shapes: Vec<egui::Shape> = output.shapes.into_iter().map(|c| c.shape).collect();
        let mut texts = Vec::new();
        while let Some(shape) = shapes.pop() {
            match shape {
                egui::Shape::Vec(inner) => shapes.extend(inner),
                egui::Shape::Text(text) => texts.push(text.galley.text().to_owned()),
                _ => {}
            }
        }
        (action, texts)
    }

    fn powered(name: &str, power_state: &str) -> ConsoleEntry {
        ConsoleEntry {
            power_state: power_state.to_owned(),
            ..entry(name)
        }
    }

    #[test]
    fn only_a_console_that_is_on_offers_to_turn_off() {
        let context = egui::Context::default();
        let entries = [powered("Den", "On"), powered("Loft", "ConnectedStandby")];

        let (_, texts) = picker_frame(&context, &entries, Vec::new());

        let buttons = texts.iter().filter(|text| *text == "Turn off").count();
        assert_eq!(buttons, 1, "{texts:?}");
    }

    #[test]
    fn the_question_asks_in_the_row_and_escape_cancels_it() {
        let context = egui::Context::default();
        let entries = [powered("Den", "On")];
        let asked = egui::Id::unique("turn-off asked");
        context.data_mut(|data| data.insert_temp(asked, entries[0].server_id.clone()));

        let (action, texts) = picker_frame(&context, &entries, Vec::new());
        assert_eq!(action, None);
        assert!(texts.contains(&"Turn off Den?".to_owned()), "{texts:?}");
        let (action, _) = picker_frame(
            &context,
            &entries,
            crate::ui_pad::events_for_key(egui::Key::Escape),
        );

        assert_eq!(action, None);
        assert_eq!(context.data(|data| data.get_temp::<String>(asked)), None);
    }

    #[test]
    fn a_new_list_replaces_the_one_shown_and_keeps_the_line() {
        let told = Some(Ended::Told("The console was asked to turn off."));
        let shown = picker(
            told.clone(),
            PickerStage::Choosing(vec![powered("Den", "On")]),
        );
        let off = vec![powered("Den", "ConnectedStandby")];

        assert!(shows_consoles(&shown));
        assert_eq!(
            after_relist(&shown, off.clone()),
            picker(told, PickerStage::Choosing(off))
        );
        assert_eq!(after_relist(&shown, Vec::new()), shown);
    }

    #[test]
    fn a_new_list_changes_no_other_screen() {
        for screen in [
            picker(None, PickerStage::Listing),
            picker(None, PickerStage::Starting(entry("Den"))),
            picker(None, PickerStage::TurningOff(entry("Den"))),
            settings_over(None, PickerStage::Choosing(vec![entry("Den")])),
        ] {
            assert!(!shows_consoles(&screen), "{screen:?}");
            assert_eq!(after_relist(&screen, vec![entry("Loft")]), screen);
        }
    }

    #[test]
    fn confirming_asks_the_console_to_turn_off() {
        let entries = vec![entry("Den"), entry("Loft")];
        let choosing = picker(Some(Ended::ByUser), PickerStage::Choosing(entries));

        assert_eq!(
            after_action(&choosing, Action::TurnOff(1)),
            (
                picker(None, PickerStage::TurningOff(entry("Loft"))),
                Some(Job::TurnOff(entry("Loft")))
            )
        );
        let turning = picker(None, PickerStage::TurningOff(entry("Loft")));
        assert_eq!(
            after_action(&turning, Action::SignOut),
            (turning.clone(), None)
        );
        assert_eq!(open_settings(&turning, draft()), turning);
    }

    #[test]
    fn each_outcome_lists_the_consoles_again_with_its_line_and_starts_nothing() {
        for (result, line) in [
            (Ok(()), "The console was asked to turn off."),
            (
                Err(CommandError::RemoteOff),
                "The console did not turn off: its remote features are off. Turn them on in its settings, under Devices & connections, Remote features.",
            ),
            (
                Err(CommandError::Unreachable),
                "The console did not turn off: Xbox Live could not be reached.",
            ),
        ] {
            let told = Some(Ended::Told(line));
            assert_eq!(
                after_turn_off(result),
                (
                    picker(told.clone(), PickerStage::Listing),
                    Some(Job::ListConsoles)
                )
            );
            let listed: Result<Vec<ConsoleEntry>, ()> = Ok(vec![entry("Den")]);
            assert_eq!(
                after_list(told.clone(), &listed, SessionStart::OnlyConsole, None).1,
                None
            );
        }
    }

    #[test]
    fn a_session_the_user_ended_turns_the_console_off_when_the_setting_is_on() {
        let den = entry("Den");

        assert_eq!(
            after_session_on(&den, Ended::ByUser, true, true),
            turning_off(&den)
        );
        assert_eq!(
            after_session_on(&den, Ended::ByUser, true, false),
            after_session(Ended::ByUser)
        );
        assert_eq!(
            after_session_on(&den, LOST, false, true),
            after_session(LOST)
        );
    }

    #[test]
    fn escape_cancels_the_sign_out_question() {
        let context = egui::Context::default();

        assert_eq!(sign_out_frame(&context, true, Vec::new()), (None, true));
        assert_eq!(
            sign_out_frame(
                &context,
                true,
                crate::ui_pad::events_for_key(egui::Key::Escape)
            ),
            (None, false)
        );
    }

    const REJECTED: &str = "The stored sign-in no longer works.";

    fn sign_in(note: Option<&'static str>, stage: SignInStage) -> UiScreen {
        UiScreen::SignIn { note, stage }
    }

    #[test]
    fn a_stored_sign_in_that_works_leads_to_the_consoles() {
        assert_eq!(
            after_check(&Ok(())),
            (picker(None, PickerStage::Listing), Some(Job::ListConsoles))
        );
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
        assert_eq!(
            after_wait(None, &Ok(())),
            (picker(None, PickerStage::Listing), Some(Job::ListConsoles))
        );
        assert_eq!(
            after_wait(None, &Err(AuthError::SignInExpired)),
            (
                sign_in(
                    None,
                    SignInStage::Failed("The code expired before the sign-in.")
                ),
                None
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
        assert_eq!(
            after_check(&Err(StoredSignInError::Auth(error))).0,
            sign_in(
                Some("Microsoft could not be reached, so the stored sign-in could not be checked."),
                SignInStage::Requesting
            )
        );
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

    fn entry(name: &str) -> ConsoleEntry {
        ConsoleEntry {
            name: name.to_owned(),
            server_id: format!("{name}-id"),
            power_state: "On".to_owned(),
        }
    }

    #[test]
    fn one_console_is_started_without_asking() {
        let only = entry("Lounge");

        assert_eq!(
            after_list::<()>(
                None,
                &Ok(vec![only.clone()]),
                SessionStart::OnlyConsole,
                None
            ),
            (
                picker(None, PickerStage::Starting(only.clone())),
                Some(Job::StartSession(only))
            )
        );
    }

    #[test]
    fn the_last_console_is_started_when_it_is_listed() {
        let list = vec![entry("Lounge"), entry("Study")];

        assert_eq!(
            after_list::<()>(
                None,
                &Ok(list.clone()),
                SessionStart::LastConsole,
                Some("Study-id")
            ),
            (
                picker(None, PickerStage::Starting(entry("Study"))),
                Some(Job::StartSession(entry("Study")))
            )
        );
    }

    #[test]
    fn without_a_listed_last_console_the_list_is_shown() {
        let only = vec![entry("Lounge")];

        for last in [None, Some("Gone-id")] {
            assert_eq!(
                after_list::<()>(None, &Ok(only.clone()), SessionStart::LastConsole, last),
                (picker(None, PickerStage::Choosing(only.clone())), None),
                "{last:?}"
            );
        }
    }

    #[test]
    fn never_shows_the_list_even_of_one_console() {
        let only = vec![entry("Lounge")];

        assert_eq!(
            after_list::<()>(
                None,
                &Ok(only.clone()),
                SessionStart::Never,
                Some("Lounge-id")
            ),
            (picker(None, PickerStage::Choosing(only)), None)
        );
    }

    #[test]
    fn after_a_session_no_rule_starts_one() {
        let list = vec![entry("Lounge")];

        for start in SessionStart::ALL {
            let (_, job) =
                after_list::<()>(Some(LOST), &Ok(list.clone()), start, Some("Lounge-id"));

            assert_eq!(job, None, "{start:?}");
        }
    }

    #[test]
    fn several_consoles_are_shown_to_choose_from() {
        let list = vec![entry("Lounge"), entry("Study")];

        assert_eq!(
            after_list::<()>(None, &Ok(list.clone()), SessionStart::OnlyConsole, None),
            (picker(None, PickerStage::Choosing(list)), None)
        );
    }

    #[test]
    fn no_console_or_a_failed_request_shows_its_reason() {
        assert_eq!(
            after_list::<()>(None, &Ok(Vec::new()), SessionStart::OnlyConsole, None),
            (
                picker(
                    None,
                    PickerStage::Failed("The streaming service lists no console for the account.")
                ),
                None
            )
        );
        assert_eq!(
            after_list::<()>(None, &Err(()), SessionStart::OnlyConsole, None),
            (
                picker(
                    None,
                    PickerStage::Failed("The consoles could not be listed.")
                ),
                None
            )
        );
    }

    #[test]
    fn the_chosen_console_is_started() {
        let study = entry("Study");
        let choosing = picker(
            None,
            PickerStage::Choosing(vec![entry("Lounge"), study.clone()]),
        );

        assert_eq!(
            after_action(&choosing, Action::Choose(1)),
            (
                picker(None, PickerStage::Starting(study.clone())),
                Some(Job::StartSession(study))
            )
        );
        assert_eq!(after_action(&choosing, Action::Choose(2)), (choosing, None));
    }

    const LOST: Ended = Ended::WithReason {
        reason: "The connection to the console failed.",
        stage: None,
    };

    #[test]
    fn try_again_lists_the_consoles_again() {
        let listing = (picker(None, PickerStage::Listing), Some(Job::ListConsoles));
        let failed = picker(
            None,
            PickerStage::Failed("The consoles could not be listed."),
        );

        assert_eq!(after_action(&failed, Action::TryAgain), listing);
    }

    #[test]
    fn the_end_of_a_session_lists_the_consoles_with_how_it_ended() {
        assert_eq!(
            after_session(LOST),
            (
                picker(Some(LOST), PickerStage::Listing),
                Some(Job::ListConsoles)
            )
        );
        assert_eq!(
            after_session(Ended::ByUser),
            (
                picker(Some(Ended::ByUser), PickerStage::Listing),
                Some(Job::ListConsoles)
            )
        );
    }

    #[test]
    fn after_a_session_the_only_console_is_shown_and_not_started() {
        let only = vec![entry("Lounge")];

        for ended in [Ended::ByUser, LOST] {
            assert_eq!(
                after_list::<()>(
                    Some(ended.clone()),
                    &Ok(only.clone()),
                    SessionStart::OnlyConsole,
                    None
                ),
                (
                    picker(Some(ended), PickerStage::Choosing(only.clone())),
                    None
                )
            );
        }
    }

    #[test]
    fn the_reason_stays_through_try_again_and_goes_with_a_choice() {
        let failed = after_list::<()>(Some(LOST), &Err(()), SessionStart::OnlyConsole, None).0;
        assert_eq!(
            failed,
            picker(
                Some(LOST),
                PickerStage::Failed("The consoles could not be listed.")
            )
        );

        assert_eq!(
            after_action(&failed, Action::TryAgain),
            (
                picker(Some(LOST), PickerStage::Listing),
                Some(Job::ListConsoles)
            )
        );

        let lounge = entry("Lounge");
        let choosing = picker(Some(LOST), PickerStage::Choosing(vec![lounge.clone()]));
        assert_eq!(
            after_action(&choosing, Action::Choose(0)),
            (
                picker(None, PickerStage::Starting(lounge.clone())),
                Some(Job::StartSession(lounge))
            )
        );
    }

    #[test]
    fn sign_out_is_offered_on_the_picker_but_not_while_a_session_starts() {
        let lounge = entry("Lounge");
        let signing_out = (UiScreen::SigningOut, Some(Job::SignOut));

        for stage in [
            PickerStage::Listing,
            PickerStage::Choosing(vec![lounge.clone()]),
            PickerStage::Failed("The consoles could not be listed."),
        ] {
            assert_eq!(
                after_action(&picker(Some(LOST), stage), Action::SignOut),
                signing_out
            );
        }

        let starting = picker(None, PickerStage::Starting(lounge));
        assert_eq!(
            after_action(&starting, Action::SignOut),
            (starting.clone(), None)
        );
    }

    /// Where each text of `wanted` starts when `screen` is drawn in a
    /// 1280 by 720 window, after `prepare` has set up the context.
    fn text_positions(
        screen: UiScreen,
        prepare: impl FnOnce(&egui::Context),
        wanted: &[&str],
    ) -> Vec<Option<egui::Pos2>> {
        text_positions_with(screen, prepare, wanted, None)
    }

    /// As [`text_positions`], with the controller's `battery` text.
    fn text_positions_with(
        mut screen: UiScreen,
        prepare: impl FnOnce(&egui::Context),
        wanted: &[&str],
        battery: Option<&str>,
    ) -> Vec<Option<egui::Pos2>> {
        let context = egui::Context::default();
        prepare(&context);
        let input = || egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280.0, 720.0),
            )),
            ..egui::RawInput::default()
        };
        // The second frame, once egui knows every widget's size.
        let mut output = context.run_ui(input(), |ui| {
            show(
                ui,
                &mut screen,
                &AuthState::SignedOut,
                battery,
                &mut LibraryView::default(),
            );
        });
        output.textures_delta.clear();
        let mut output = context.run_ui(input(), |ui| {
            show(
                ui,
                &mut screen,
                &AuthState::SignedOut,
                battery,
                &mut LibraryView::default(),
            );
        });
        output.textures_delta.clear();
        let mut texts = Vec::new();
        let mut shapes: Vec<egui::Shape> = output
            .shapes
            .into_iter()
            .map(|clipped| clipped.shape)
            .collect();
        while let Some(shape) = shapes.pop() {
            match shape {
                egui::Shape::Vec(inner) => shapes.extend(inner),
                egui::Shape::Text(text) => texts.push((text.galley.text().to_owned(), text.pos)),
                _ => {}
            }
        }
        wanted
            .iter()
            .map(|want| {
                texts
                    .iter()
                    .find(|(text, _)| text == want)
                    .map(|(_, pos)| *pos)
            })
            .collect()
    }

    #[test]
    fn settings_and_sign_out_stay_put_whatever_the_picker_shows() {
        let buttons = ["Settings", "Sign out"];
        let consoles = vec![entry("Lounge"), entry("Den"), entry("Office")];
        let screens = [
            picker(None, PickerStage::Listing),
            picker(Some(LOST), PickerStage::Choosing(consoles)),
            picker(
                None,
                PickerStage::Failed("The consoles could not be listed."),
            ),
        ];

        let places: Vec<_> = screens
            .into_iter()
            .map(|screen| text_positions(screen, |_| {}, &buttons))
            .collect();

        assert!(places[0].iter().all(Option::is_some), "{places:?}");
        assert!(places.iter().all(|place| place == &places[0]), "{places:?}");
        let (settings, sign_out) = (places[0][0].unwrap(), places[0][1].unwrap());
        assert!(settings.x > 1000.0 && sign_out.x < settings.x, "{places:?}");
    }

    #[test]
    fn the_picker_shows_the_controllers_battery_beside_its_heading() {
        let wanted = ["Consoles", "Controller 60 %", "Settings"];

        let places = text_positions_with(
            picker(None, PickerStage::Listing),
            |_| {},
            &wanted,
            Some("Controller 60 %"),
        );
        let without = text_positions(picker(None, PickerStage::Listing), |_| {}, &wanted);

        let (heading, battery, settings) = (
            places[0].unwrap(),
            places[1].expect("the battery is shown"),
            places[2].unwrap(),
        );
        assert!(
            heading.x < battery.x && battery.x < settings.x,
            "{places:?}"
        );
        assert_eq!(without[1], None);
        assert_eq!(without[2], places[2], "the buttons stay put");
    }

    #[test]
    fn the_sign_out_question_opens_left_of_settings_and_reads_left_to_right() {
        let listing = || picker(None, PickerStage::Listing);
        let question = "Sign out? The next sign-in needs a code.";
        let before = text_positions(listing(), |_| {}, &["Settings"]);

        let asked = text_positions(
            listing(),
            |context| {
                context.data_mut(|data| data.insert_temp(egui::Id::unique("sign-out asked"), true));
            },
            &["Settings", question, "Sign out", "Cancel"],
        );

        assert_eq!(asked[0], before[0]);
        let x: Vec<f32> = asked.iter().map(|pos| pos.expect("shown").x).collect();
        assert!(x[1] < x[2] && x[2] < x[3] && x[3] < x[0], "{asked:?}");
    }

    #[test]
    fn after_the_sign_out_a_new_code_is_asked_for() {
        assert_eq!(after_sign_out::<()>(&Ok(())), requesting(None));
    }

    #[test]
    fn a_sign_in_that_could_not_be_deleted_is_noted() {
        assert_eq!(
            after_sign_out(&Err(())),
            (
                sign_in(Some(NOT_DELETED), SignInStage::Requesting),
                Some(Job::RequestCode)
            )
        );
    }

    fn draft() -> SettingsDraft {
        SettingsDraft::new(
            &crate::config_edit::Settings::default(),
            crate::settings_screen::Offered {
                controllers: Vec::new(),
                window_mode: crate::window_mode::WindowMode::Windowed,
                exclusive_offered: false,
                decoders: Vec::new(),
                renderers: Vec::new(),
            },
        )
    }

    fn settings_over(ended: Option<Ended>, stage: PickerStage) -> UiScreen {
        UiScreen::Settings {
            draft: Box::new(draft()),
            ended,
            stage,
        }
    }

    /// The settings over the picker, drawn in the main window `width` by
    /// `height`, with the remap view open when `remap`.
    fn settings_texts(width: f32, height: f32, remap: bool) -> Vec<(String, egui::Rect)> {
        let mut draft = draft();
        if remap {
            draft.open_remap();
        }
        let mut screen = UiScreen::Settings {
            draft: Box::new(draft),
            ended: None,
            stage: PickerStage::Choosing(vec![entry("Den")]),
        };
        let mut library = LibraryView::default();
        crate::settings_screen::tests::texts_in_window(width, height, |ui| {
            show(ui, &mut screen, &AuthState::SignedOut, None, &mut library);
        })
    }

    #[test]
    fn the_settings_buttons_show_in_the_default_window() {
        use crate::settings_screen::tests::drawn_inside;

        let texts = settings_texts(1280.0, 720.0, false);
        drawn_inside(&texts, "Save", 1280.0, 720.0);
        drawn_inside(&texts, "Cancel", 1280.0, 720.0);
        let texts = settings_texts(1280.0, 720.0, true);
        drawn_inside(&texts, "Back", 1280.0, 720.0);
    }

    #[test]
    fn the_settings_buttons_follow_the_rows_in_a_tall_window() {
        let texts = settings_texts(1280.0, 2400.0, false);
        let gap = crate::settings_screen::tests::gap_above(&texts, "Save");
        assert!(gap < 60.0, "{gap}");
    }

    #[test]
    fn the_settings_open_from_the_picker_but_not_while_a_session_starts() {
        let choosing = picker(Some(LOST), PickerStage::Choosing(vec![entry("Lounge")]));
        let starting = picker(None, PickerStage::Starting(entry("Lounge")));

        assert_eq!(
            open_settings(&choosing, draft()),
            settings_over(Some(LOST), PickerStage::Choosing(vec![entry("Lounge")]))
        );
        assert_eq!(open_settings(&starting, draft()), starting);
    }

    #[test]
    fn cancel_and_a_save_return_to_the_picker_as_it_was() {
        let settings = settings_over(Some(LOST), PickerStage::Choosing(vec![entry("Lounge")]));
        let picker = picker(Some(LOST), PickerStage::Choosing(vec![entry("Lounge")]));

        assert_eq!(
            after_action(&settings, Action::Settings(SettingsAction::Cancel)),
            (picker.clone(), None)
        );
        assert_eq!(after_save(&settings, Ok(())), picker);
    }

    #[test]
    fn a_refused_or_failed_save_keeps_the_settings_with_the_reason() {
        let settings = settings_over(None, PickerStage::Listing);
        let with = |failure| UiScreen::Settings {
            draft: Box::new(SettingsDraft {
                failure: Some(failure),
                ..draft()
            }),
            ended: None,
            stage: PickerStage::Listing,
        };

        assert_eq!(
            after_action(&settings, Action::Settings(SettingsAction::Refused("No."))),
            (with("No."), None)
        );
        assert_eq!(
            after_save(&settings, Err("The settings could not be saved.")),
            with("The settings could not be saved.")
        );
    }

    #[test]
    fn a_chosen_folder_fills_the_settings_but_not_another_screen() {
        let settings = settings_over(None, PickerStage::Listing);
        let picker = picker(None, PickerStage::Listing);
        let folder = if cfg!(windows) { "C:/clips" } else { "/clips" };

        match after_pick(&settings, std::path::Path::new(folder)) {
            UiScreen::Settings { draft, .. } => assert_eq!(draft.folder, folder),
            other => panic!("the settings closed: {other:?}"),
        }
        assert_eq!(after_pick(&picker, std::path::Path::new(folder)), picker);
    }

    #[test]
    fn a_binding_is_set_by_pressing_it_on_the_settings_only() {
        use crate::key_bindings::ClientAction;
        let settings = settings_over(None, PickerStage::Listing);
        let picker = picker(None, PickerStage::Listing);

        let (capturing, job) = after_action(
            &settings,
            Action::Settings(SettingsAction::CaptureKey(ClientAction::NextWindowMode)),
        );
        assert_eq!(job, None);
        assert!(is_capturing(&capturing));

        let done = after_capture(&capturing, Some("F12".parse().unwrap()));
        assert!(!is_capturing(&done));
        match done {
            UiScreen::Settings { draft, .. } => {
                assert_eq!(draft.keys.window_mode.to_string(), "F12")
            }
            other => panic!("the settings closed: {other:?}"),
        }
        assert_eq!(after_capture(&picker, None), picker);
    }

    /// Runs a frame of the picker choosing among `entries`, with the
    /// library view `library` and `events`. Gives its action and the texts
    /// drawn with their rectangles.
    fn main_window_frame(
        context: &egui::Context,
        entries: &[ConsoleEntry],
        library: &mut LibraryView,
        events: Vec<egui::Event>,
    ) -> (Option<Action>, Vec<(String, egui::Rect)>) {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280.0, 720.0),
            )),
            events,
            ..egui::RawInput::default()
        };
        let mut screen = picker(None, PickerStage::Choosing(entries.to_vec()));
        let mut action = None;
        let mut output = context.run_ui(input, |ui| {
            action = show(ui, &mut screen, &AuthState::SignedOut, None, library);
        });
        output.textures_delta.clear();
        let mut shapes: Vec<egui::Shape> = output.shapes.into_iter().map(|c| c.shape).collect();
        let mut texts = Vec::new();
        while let Some(shape) = shapes.pop() {
            match shape {
                egui::Shape::Vec(inner) => shapes.extend(inner),
                egui::Shape::Text(text) => {
                    let rect = text.galley.rect.translate(text.pos.to_vec2());
                    texts.push((text.galley.text().to_owned(), rect));
                }
                _ => {}
            }
        }
        (action, texts)
    }

    fn click_at(at: egui::Pos2) -> Vec<egui::Event> {
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        vec![egui::Event::PointerMoved(at), button(true), button(false)]
    }

    #[test]
    fn the_tabs_switch_between_the_consoles_and_the_library() {
        let context = egui::Context::default();
        let entries = [entry("Den")];
        let mut library = LibraryView::default();

        let (_, texts) = main_window_frame(&context, &entries, &mut library, Vec::new());
        let shown: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
        assert!(shown.contains(&"Choose a console."), "{shown:?}");
        let tab = texts
            .iter()
            .find(|(text, _)| text == "My library")
            .unwrap()
            .1;
        let (action, _) =
            main_window_frame(&context, &entries, &mut library, click_at(tab.center()));
        assert_eq!(action, Some(Action::ShowTab(Tab::Library)));

        library.tab = Tab::Library;
        library.console = Some("Den-id".to_owned());
        let (_, texts) = main_window_frame(&context, &entries, &mut library, Vec::new());
        let shown: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
        assert!(!shown.contains(&"Choose a console."), "{shown:?}");
        assert!(shown.contains(&crate::library::NO_GAMES), "{shown:?}");
        let tab = texts.iter().find(|(text, _)| text == "Consoles").unwrap().1;
        let (action, _) =
            main_window_frame(&context, &entries, &mut library, click_at(tab.center()));
        assert_eq!(action, Some(Action::ShowTab(Tab::Consoles)));
    }

    #[test]
    fn choosing_a_game_starts_its_console_with_the_launch() {
        let entries = vec![entry("Den"), entry("Loft")];
        let choosing = picker(None, PickerStage::Choosing(entries.clone()));

        let launched = after_action(
            &choosing,
            Action::Launch {
                server_id: "Loft-id".to_owned(),
                product_id: "AAA111".to_owned(),
            },
        );

        assert_eq!(
            launched,
            (
                picker(None, PickerStage::Starting(entries[1].clone())),
                Some(Job::StartGame(entries[1].clone(), "AAA111".to_owned())),
            )
        );
        let unlisted = after_action(
            &choosing,
            Action::Launch {
                server_id: "Gone-id".to_owned(),
                product_id: "AAA111".to_owned(),
            },
        );
        assert_eq!(unlisted, (choosing, None));
    }
}
