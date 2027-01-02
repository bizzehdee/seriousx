//! The screens that the window shows before a session, and the steps that
//! lead from one to the next.

use seriousx_input::PadInput;

use crate::button_reader::Told;
use crate::key_bindings::Binding;
use crate::settings_screen::{Section, SettingsAction, SettingsDraft, Target};
use std::{
    borrow::Cow,
    time::{Duration, Instant, SystemTime},
};

use seriousx_auth::{AuthError, AuthState};
use seriousx_signalling::ConsoleList;

use crate::library_view::{LibraryView, Place, Tab};
use crate::{
    account_menu::{AccountAction, AccountMenu},
    cloud_library::CloudGame,
    config::SessionStart,
    console_command::CommandError,
    console_power::PowerChange,
    console_view,
    controller_access::ControllerAccess,
    loading,
    main_frame::{self, Chosen, Corner},
    platform_output::is_openable,
    release_check::{self, Releases},
    stored_sign_in::StoredSignInError,
    text, theme,
};

/// How large the sign-in code is drawn, in points: readable from across a
/// room.
const CODE_SIZE: f32 = 64.0;
/// The height of the sign-in's contents, in points, to centre them.
const SIGN_IN_HEIGHT: f32 = 320.0;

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
        reason: Cow<'static, str>,
        /// The stage that a failed start had reached, and how long it ran.
        stage: Option<String>,
    },
    /// Not a session's end: what became of the request to turn a console
    /// off, in one sentence (#211). Like an end, it keeps the picker from
    /// starting a session by itself.
    Told(&'static str),
    /// A console was asked to turn off, which the picker says until it asks
    /// for the consoles again.
    AskedToTurnOff,
}

impl Ended {
    /// The same end, with its line in the language shown now.
    fn again(self) -> Self {
        match self {
            Self::WithReason { reason, stage } => Self::WithReason {
                reason: match reason {
                    Cow::Borrowed(reason) => text::again(reason).into(),
                    // It holds a code of the service, and stays as it is.
                    Cow::Owned(reason) => reason.into(),
                },
                stage,
            },
            Self::Told(line) => Self::Told(text::again(line)),
            Self::ByUser | Self::AskedToTurnOff => self,
        }
    }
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
    /// The model, in the service's words, such as "XboxSeriesX".
    pub(crate) console_type: String,
    pub(crate) power_state: String,
    /// What became of a request to turn it on or off (#228).
    pub(crate) change: PowerChange,
}

/// The consoles of `list`, in its order.
pub(crate) fn entries(list: &ConsoleList) -> Vec<ConsoleEntry> {
    list.consoles
        .iter()
        .map(|console| ConsoleEntry {
            name: console.name().to_owned(),
            server_id: console.server_id().to_owned(),
            console_type: console.console_type().to_owned(),
            power_state: console.power_state().to_owned(),
            change: PowerChange::NotAsked,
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
    /// A session of the cloud game of this name is starting, or running
    /// (#237).
    StartingInCloud(String),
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
    /// Start a session of this cloud game and show it, until it ends
    /// (#237).
    StartCloudGame(CloudGame),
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
    /// Chose this tab of the main window (#212).
    ShowTab(Tab),
    /// Chose to see the games of the console of this server ID (#212).
    LibraryConsole(String),
    /// Chose to start this game on this console (#212).
    Launch {
        server_id: String,
        product_id: String,
    },
    /// Chose to play this game in the cloud (#237).
    PlayInCloud(CloudGame),
    /// Asked the console of this server ID to install the game of this
    /// product ID (#252).
    Install {
        server_id: String,
        product_id: String,
    },
    /// Confirmed that the game of this product ID is uninstalled from the
    /// console of this server ID (#253).
    Uninstall {
        server_id: String,
        product_id: String,
    },
    /// Asked to turn the console of this server ID on (#263).
    TurnOn(String),
    /// Said whether newer releases are looked for (#218).
    CheckReleases(bool),
    /// Did this on the settings screen.
    Settings(SettingsAction),
    /// Did this with the accounts (#286).
    Account(AccountAction),
}

/// The screen and the job after the sign-out.
pub(crate) fn after_sign_out<E>(result: &Result<(), E>) -> (UiScreen, Option<Job>) {
    requesting(result.as_ref().err().map(|_| text::sign_in_not_deleted()))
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
            picker(ended, PickerStage::Failed(text::picker_no_consoles())),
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
            picker(ended, PickerStage::Failed(text::picker_not_listed())),
            None,
        ),
    }
}

/// Whether `screen` is the picker with nothing to wait for, where the
/// library can show the cloud's games: also without a console (#237).
pub(crate) fn offers_library(screen: &UiScreen) -> bool {
    matches!(
        screen,
        UiScreen::Consoles {
            stage: PickerStage::Choosing(_) | PickerStage::Failed(_),
            ..
        }
    )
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

/// Whether `screen` shows the settings' choice of the cloud's region, whose
/// regions are then asked for (#238).
pub(crate) fn shows_cloud_region(screen: &UiScreen) -> bool {
    matches!(screen, UiScreen::Settings { draft, .. } if draft.section == Section::Network)
}

/// The screen as the consoles are about to be asked for again: without the
/// line that a console was asked to turn off, which has been read by then.
/// A line that says why something failed stays.
pub(crate) fn before_relist(screen: &UiScreen) -> UiScreen {
    match screen {
        UiScreen::Consoles {
            ended: Some(Ended::AskedToTurnOff),
            stage,
        } => picker(None, stage.clone()),
        _ => screen.clone(),
    }
}

/// The consoles to choose from on `screen`; none on another screen.
pub(crate) fn shown_consoles(screen: &mut UiScreen) -> &mut [ConsoleEntry] {
    match screen {
        UiScreen::Consoles {
            stage: PickerStage::Choosing(entries),
            ..
        } => entries,
        _ => &mut [],
    }
}

/// The picker with `line` above it, in place of the one there (#263).
/// Another screen stays as it is.
pub(crate) fn told(screen: &UiScreen, line: Option<&'static str>) -> UiScreen {
    match screen {
        UiScreen::Consoles { stage, .. } => picker(line.map(Ended::Told), stage.clone()),
        _ => screen.clone(),
    }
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

/// The console that `screen` waits on after asking it to turn off, when
/// `result` says that the request was accepted (#228).
pub(crate) fn asked_to_turn_off<'a>(
    screen: &'a UiScreen,
    result: &Result<(), CommandError>,
) -> Option<&'a ConsoleEntry> {
    match (screen, result) {
        (
            UiScreen::Consoles {
                stage: PickerStage::TurningOff(entry),
                ..
            },
            Ok(()),
        ) => Some(entry),
        _ => None,
    }
}

/// The picker, about to list the consoles again, with the line that says
/// what became of the request to turn a console off (#211).
pub(crate) fn after_turn_off(result: Result<(), CommandError>) -> (UiScreen, Option<Job>) {
    listing(Some(match result {
        Ok(()) => Ended::AskedToTurnOff,
        Err(error) => Ended::Told(error.turn_off_line()),
    }))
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
        Err(StoredSignInError::Rejected) => Some(text::sign_in_stored_rejected()),
        Err(StoredSignInError::Auth(AuthError::Transport { .. })) => {
            Some(text::sign_in_not_checked())
        }
        Err(StoredSignInError::Auth(_)) => Some(text::sign_in_stored_not_used()),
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
        // An account without consoles can play in the cloud too.
        (
            UiScreen::Consoles {
                stage: PickerStage::Choosing(_) | PickerStage::Failed(_),
                ..
            },
            Action::PlayInCloud(game),
        ) => (
            picker(None, PickerStage::StartingInCloud(game.name.clone())),
            Some(Job::StartCloudGame(game)),
        ),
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
        (UiScreen::Settings { ended, stage, .. }, Action::Settings(SettingsAction::Cancel)) => (
            UiScreen::Consoles {
                ended: ended.clone(),
                stage: stage.clone(),
            },
            None,
        ),
        (UiScreen::Settings { .. }, Action::Settings(SettingsAction::SignOut)) => {
            (UiScreen::SigningOut, Some(Job::SignOut))
        }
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

/// The screen beneath the settings on `screen`, for another tab to show;
/// or, with unsaved changes, the settings with why they stay. Any other
/// screen is as it was.
pub(crate) fn leave_settings(screen: &UiScreen) -> Result<UiScreen, Box<UiScreen>> {
    match screen {
        UiScreen::Settings { draft, .. } if draft.changed() => Err(Box::new(after_save(
            screen,
            Err(text::settings_save_first().into()),
        ))),
        UiScreen::Settings { ended, stage, .. } => Ok(picker(ended.clone(), stage.clone())),
        _ => Ok(screen.clone()),
    }
}

/// The settings screen with `draft`, opened from the picker on `screen`;
/// any other screen stays.
pub(crate) fn open_settings(screen: &UiScreen, draft: SettingsDraft) -> UiScreen {
    match screen {
        UiScreen::Consoles { ended, stage }
            if !matches!(
                stage,
                PickerStage::Starting(_)
                    | PickerStage::StartingInCloud(_)
                    | PickerStage::TurningOff(_)
            ) =>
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

/// The screen after the reader of the controller `told` something for the
/// remapping on `screen`; none when the controllers could not be read.
/// Any other screen stays.
pub(crate) fn after_told(screen: &UiScreen, told: Option<Told>, now: Instant) -> UiScreen {
    match screen {
        UiScreen::Settings {
            draft,
            ended,
            stage,
        } => {
            let mut draft = draft.clone();
            draft.take_told(told, now);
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
pub(crate) fn after_save(screen: &UiScreen, result: Result<(), Cow<'static, str>>) -> UiScreen {
    match (screen, result) {
        (UiScreen::Settings { ended, stage, .. }, Ok(())) => UiScreen::Consoles {
            // The save may have changed the language.
            ended: ended.clone().map(Ended::again),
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
        AuthError::SignInExpired => text::sign_in_expired(),
        AuthError::SignInDeclined => text::sign_in_declined(),
        AuthError::Transport { .. } => text::sign_in_unreachable(),
        _ => text::sign_in_failed(),
    }
}

/// How long the code still works, in words.
pub(crate) fn minutes_left(expires_at: SystemTime, now: SystemTime) -> String {
    let left = expires_at.duration_since(now).unwrap_or(Duration::ZERO);
    let minutes = left.as_secs() / 60;
    match minutes {
        0 => text::sign_in_code_under_a_minute().to_owned(),
        _ => text::sign_in_code_minutes(minutes),
    }
}

/// What the picker tells beside the consoles.
#[derive(Debug, Default)]
pub(crate) struct Notes {
    /// The check for a newer release (#218).
    pub(crate) releases: Releases,
    /// Whether the snap may read controllers (#301).
    pub(crate) controllers: ControllerAccess,
}

/// The room beneath the consoles for the line of a newer release (#218).
const RELEASE_LINE: f32 = 34.0;

/// Draws `screen` over the whole window. `auth` is the sign-in state, for
/// the address and the code; `battery` is the text of the controller's
/// battery, when it is known, which the picker shows (#217); `notes` has
/// what the picker tells beside the consoles, and `accounts` the name in the header and the list of accounts (#286). Gives
/// what the user did, if anything.
pub(crate) fn show(
    ui: &mut egui::Ui,
    screen: &mut UiScreen,
    auth: &AuthState,
    battery: Option<&str>,
    library: &mut LibraryView,
    notes: &mut Notes,
    accounts: &mut AccountMenu,
) -> Option<Action> {
    let corner = Corner {
        battery,
        account: None,
    };
    // Not over a start, nor over the sign-in, which comes first.
    let answer = if accounts.is_open() {
        accounts.show(ui).map(Action::Account)
    } else if offers_library(screen) {
        notes.releases.ask(ui).map(Action::CheckReleases)
    } else {
        None
    };
    theme::fill_window(ui.ctx());
    let frame = egui::Frame::new().fill(theme::GROUND);
    let action = egui::CentralPanel::default()
        .frame(frame)
        .show(ui, |ui| match screen {
            UiScreen::Checking => {
                loading::show(ui, None, &[]);
                None
            }
            UiScreen::Consoles {
                stage: PickerStage::Starting(entry),
                ..
            } => {
                loading::show(ui, Some(&loading::connecting_to(&entry.name)), &[]);
                None
            }
            UiScreen::Consoles {
                stage: PickerStage::StartingInCloud(name),
                ..
            } => {
                loading::show(ui, Some(&loading::starting_in_cloud(name)), &[]);
                None
            }
            UiScreen::SigningOut => {
                loading::show(ui, Some(text::loading_signing_out()), &[]);
                None
            }
            UiScreen::SignIn { note, stage } => {
                let hints: &[main_frame::Hint] = match stage {
                    SignInStage::Requesting => &[],
                    SignInStage::Waiting | SignInStage::Failed(_) => &[("A", text::hint_select())],
                };
                let beside = accounts.beside_sign_in();
                main_frame::show(ui, None, corner, hints, |ui| {
                    // Escape, or B on a controller, goes back.
                    let left = matches!(beside, Some((_, AccountAction::StopAdding)))
                        && crate::settings_screen::back_pressed(ui);
                    let other = beside.and_then(|(label, action)| {
                        let pressed = ui.horizontal(|ui| ui.button(label)).inner.clicked();
                        (pressed || left).then_some(Action::Account(action))
                    });
                    show_sign_in(ui, *stage, *note, auth).or(other)
                })
                .1
            }
            UiScreen::Consoles { ended, stage } => {
                // The settings are a screen of their own.
                let tab = match library.tab {
                    tab @ (Tab::Library | Tab::Friends | Tab::Captures) => tab,
                    Tab::Consoles | Tab::Settings => Tab::Consoles,
                };
                let power = match stage {
                    PickerStage::Choosing(entries) => console_view::power_hint(entries, library),
                    _ => None,
                };
                library.store_view.account = accounts.name().map(str::to_owned);
                let in_store = library.place == Place::Store;
                let hints = picker_hints(
                    tab,
                    library.page_open(),
                    library.friends.plays_known,
                    power,
                    in_store,
                );
                let corner = Corner {
                    account: accounts.name(),
                    ..corner
                };
                let (chosen, action) = main_frame::show(ui, Some(tab), corner, &hints, |ui| {
                    show_ended(ui, ended.as_ref());
                    if tab == Tab::Consoles {
                        notes.controllers.show(ui);
                    }
                    let newer = notes.releases.newer.filter(|_| tab == Tab::Consoles);
                    if newer.is_some() {
                        ui.set_max_height(ui.available_height() - RELEASE_LINE);
                    }
                    let action = match stage {
                        _ if tab == Tab::Friends => {
                            library.show_friends(ui);
                            None
                        }
                        _ if tab == Tab::Captures => {
                            library.captures.show(ui);
                            None
                        }
                        PickerStage::Choosing(entries) if tab == Tab::Library => {
                            library.show(ui, entries, None)
                        }
                        PickerStage::Failed(why) if tab == Tab::Library => {
                            library.show(ui, &[], Some(why))
                        }
                        PickerStage::Choosing(entries) => console_view::show(ui, entries, library),
                        _ => show_stage(ui, stage),
                    };
                    if let Some(release) = newer {
                        ui.add_space(8.0);
                        release_check::link(ui, release, text::release_available(release));
                    }
                    action
                });
                chosen.map(header_action).or(action)
            }
            UiScreen::Settings { draft, .. } => {
                let mut hints = vec![("A", text::hint_change()), ("B", text::hint_cancel())];
                hints.extend(main_frame::tab_hints());
                let corner = Corner {
                    account: accounts.name(),
                    ..corner
                };
                let (chosen, action) =
                    main_frame::show(ui, Some(Tab::Settings), corner, &hints, |ui| draft.show(ui));
                action
                    .map(|action| match action {
                        SettingsAction::Accounts => Action::Account(AccountAction::Open),
                        action => Action::Settings(action),
                    })
                    .or(chosen.map(header_action))
            }
        })
        .inner;
    answer.or(action)
}

fn header_action(chosen: Chosen) -> Action {
    match chosen {
        Chosen::Tab(tab) => Action::ShowTab(tab),
        Chosen::Account => Action::Account(AccountAction::Open),
    }
}

/// The picker as it opens after a switch to another account, with `line`
/// above it if there is one: as after a session, no session starts by itself
/// (#286). Any other screen stays.
pub(crate) fn switched(screen: UiScreen, line: Option<&'static str>) -> UiScreen {
    match screen {
        UiScreen::Consoles { ended: None, stage } => {
            picker(Some(line.map_or(Ended::ByUser, Ended::Told)), stage)
        }
        screen => screen,
    }
}

/// Whether the friends tab shows.
pub(crate) fn shows_friends(screen: &UiScreen, library: &LibraryView) -> bool {
    matches!(screen, UiScreen::Consoles { .. }) && library.tab == Tab::Friends
}

/// Whether the captures tab shows.
pub(crate) fn shows_captures(screen: &UiScreen, library: &LibraryView) -> bool {
    matches!(screen, UiScreen::Consoles { .. }) && library.tab == Tab::Captures
}

/// What the controller's buttons do on `tab` of the picker.
/// `page` is whether the page of a game shows, and `plays` whether a friend
/// plays a game that can be opened; `power` is what X does on a console.
fn picker_hints(
    tab: Tab,
    page: bool,
    plays: bool,
    power: Option<&'static str>,
    in_store: bool,
) -> Vec<main_frame::Hint> {
    let mut hints = match tab {
        Tab::Library if page => vec![("A", text::hint_select()), ("B", text::button_back())],
        Tab::Library if in_store => vec![("A", text::hint_select()), ("Y", text::hint_search())],
        Tab::Library => vec![
            ("A", text::hint_select()),
            ("X", text::hint_filter()),
            ("Y", text::hint_search()),
        ],
        Tab::Friends if plays => vec![("A", text::hint_select())],
        Tab::Friends => Vec::new(),
        Tab::Captures => vec![("A", text::hint_select())],
        Tab::Consoles | Tab::Settings => {
            let power = power.map(|power| ("X", power));
            [("A", text::hint_select())]
                .into_iter()
                .chain(power)
                .collect()
        }
    };
    hints.extend(main_frame::tab_hints());
    hints
}

/// How the last session ended, or what became of a request, above the
/// picker.
fn show_ended(ui: &mut egui::Ui, ended: Option<&Ended>) {
    let line = match ended {
        Some(Ended::WithReason {
            reason,
            stage: Some(stage),
        }) => text::end_reason_and_stage(reason, stage),
        Some(Ended::WithReason {
            reason,
            stage: None,
        }) => reason.clone().into_owned(),
        Some(Ended::Told(line)) => (*line).to_owned(),
        Some(Ended::AskedToTurnOff) => text::turn_off_asked().to_owned(),
        Some(Ended::ByUser) | None => return,
    };
    egui::Frame::new()
        .fill(theme::RAISED)
        .corner_radius(theme::BUTTON_CORNER)
        .inner_margin(egui::Margin::symmetric(18, 10))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.add(egui::Label::new(line).wrap());
        });
    ui.add_space(14.0);
}

/// The picker while it lists no consoles.
fn show_stage(ui: &mut egui::Ui, stage: &PickerStage) -> Option<Action> {
    match stage {
        PickerStage::Listing => {
            ui.label(text::picker_listing());
            None
        }
        PickerStage::TurningOff(entry) => {
            ui.label(text::picker_asking_to_turn_off(&entry.name));
            None
        }
        PickerStage::Failed(reason) => {
            ui.label(*reason);
            ui.add_space(12.0);
            ui.add(theme::main_button(text::button_try_again()))
                .clicked()
                .then_some(Action::TryAgain)
        }
        // Drawn by `show`.
        PickerStage::Choosing(_) | PickerStage::Starting(_) | PickerStage::StartingInCloud(_) => {
            None
        }
    }
}

/// The sign-in: what to do at the left, and the code at the right, or
/// beneath on a narrow window.
fn show_sign_in(
    ui: &mut egui::Ui,
    stage: SignInStage,
    note: Option<&str>,
    auth: &AuthState,
) -> Option<Action> {
    let AuthState::AwaitingUser {
        url,
        code,
        expires_at,
    } = auth
    else {
        return show_no_code(ui, stage, note);
    };
    if stage != SignInStage::Waiting {
        return show_no_code(ui, stage, note);
    }
    egui::ScrollArea::vertical()
        .id_salt("sign-in")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.add_space(((ui.available_height() - SIGN_IN_HEIGHT) / 2.0).max(0.0));
            let wide = ui.available_width() >= 900.0;
            let what = |ui: &mut egui::Ui| {
                ui.label(theme::semibold(text::sign_in_title(), theme::TITLE));
                if let Some(note) = note {
                    ui.label(note);
                }
                ui.add_space(8.0);
                ui.label(text::sign_in_open());
                let address = theme::semibold(url, theme::HEADING);
                if is_openable(url) {
                    // The column would stretch it.
                    ui.horizontal(|ui| ui.hyperlink_to(address, url));
                } else {
                    ui.label(address);
                }
                ui.label(text::sign_in_enter());
            };
            let the_code = |ui: &mut egui::Ui| {
                egui::Frame::new()
                    .fill(theme::SURFACE)
                    .corner_radius(theme::PANEL_CORNER)
                    .inner_margin(36)
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.label(theme::quiet(text::sign_in_your_code()));
                        ui.label(theme::semibold(code, CODE_SIZE));
                        ui.add_space(12.0);
                        copy_button(ui, code);
                        ui.add_space(16.0);
                        ui.label(theme::quiet(minutes_left(*expires_at, SystemTime::now())));
                        ui.label(theme::quiet(text::sign_in_waiting()));
                    });
            };
            if wide {
                ui.columns(2, |columns| {
                    columns[0].add_space(60.0);
                    what(&mut columns[0]);
                    the_code(&mut columns[1]);
                });
            } else {
                what(ui);
                ui.add_space(20.0);
                the_code(ui);
            }
        });
    None
}

/// The sign-in while there is no code to show.
fn show_no_code(ui: &mut egui::Ui, stage: SignInStage, note: Option<&str>) -> Option<Action> {
    ui.label(theme::semibold(text::sign_in_title(), theme::TITLE));
    ui.add_space(8.0);
    if let Some(note) = note {
        ui.label(note);
    }
    match stage {
        SignInStage::Failed(reason) => {
            ui.label(reason);
            ui.add_space(12.0);
            ui.add(theme::main_button(text::sign_in_new_code()))
                .clicked()
                .then_some(Action::NewCode)
        }
        SignInStage::Requesting | SignInStage::Waiting => {
            ui.label(text::sign_in_asking());
            None
        }
    }
}

/// A button that copies `code`, and reads "Copied" once that code is
/// copied.
fn copy_button(ui: &mut egui::Ui, code: &str) {
    let id = egui::Id::unique("copied sign-in code");
    let copied = ui.data(|data| data.get_temp::<String>(id)).as_deref() == Some(code);
    let label = if copied {
        text::sign_in_copied()
    } else {
        text::sign_in_copy()
    };
    let button = theme::main_button(label).min_size(egui::vec2(180.0, theme::CONTROL));
    // The column would stretch it.
    if ui.horizontal(|ui| ui.add(button)).inner.clicked() {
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
            egui::CentralPanel::default().show(ui, |ui| {
                action = crate::settings_screen::sign_out_control(ui)
                    .then_some(Action::Settings(SettingsAction::SignOut));
            });
        });
        output.textures_delta.clear();
        let still = context
            .data(|data| data.get_temp::<bool>(id))
            .unwrap_or(false);
        (action, still)
    }

    fn powered(name: &str, power_state: &str) -> ConsoleEntry {
        ConsoleEntry {
            power_state: power_state.to_owned(),
            ..entry(name)
        }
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
    fn no_session_starts_by_itself_after_a_switch_of_account() {
        let (screen, _) = after_check(&Ok(()));
        let UiScreen::Consoles { ended, .. } = switched(screen, Some("Renewed.")) else {
            panic!("not the picker");
        };
        assert_eq!(ended, Some(Ended::Told("Renewed.")));

        let one = Ok::<_, ()>(vec![entry("Den")]);
        let (shown, job) = after_list(ended.clone(), &one, SessionStart::OnlyConsole, None);

        assert_eq!(job, None);
        assert_eq!(
            shown,
            picker(ended, PickerStage::Choosing(vec![entry("Den")]))
        );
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
    fn asking_again_drops_the_turn_off_line_but_not_a_failure() {
        let choosing = PickerStage::Choosing(vec![entry("Loft")]);
        let asked = picker(Some(Ended::AskedToTurnOff), choosing.clone());
        assert_eq!(before_relist(&asked), picker(None, choosing.clone()));

        let refused = CommandError::RemoteOff.turn_off_line();
        for ended in [Ended::Told(refused), LOST] {
            let shown = picker(Some(ended), choosing.clone());
            assert_eq!(before_relist(&shown), shown);
        }
    }

    #[test]
    fn a_line_replaces_the_one_above_the_picker_and_no_other_screen() {
        let choosing = PickerStage::Choosing(vec![entry("Den")]);
        let mut shown = picker(Some(Ended::AskedToTurnOff), choosing.clone());
        assert_eq!(told(&shown, None), picker(None, choosing.clone()));
        let line = CommandError::Refused.turn_on_line();
        let after = picker(Some(Ended::Told(line)), choosing);
        assert_eq!(told(&shown, Some(line)), after);
        assert_eq!(told(&UiScreen::Checking, Some(line)), UiScreen::Checking);
        assert_eq!(shown_consoles(&mut shown).len(), 1);
        assert!(shown_consoles(&mut UiScreen::Checking).is_empty());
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
        assert_eq!(open_settings(&turning, draft()), turning);
    }

    #[test]
    fn only_an_accepted_request_leaves_a_console_turning_off() {
        let turning = picker(None, PickerStage::TurningOff(entry("Den")));
        assert_eq!(asked_to_turn_off(&turning, &Ok(())), Some(&entry("Den")));
        assert_eq!(
            asked_to_turn_off(&turning, &Err(CommandError::Refused)),
            None
        );
    }

    #[test]
    fn a_save_shows_the_kept_line_in_the_new_language() {
        let ended = |line| {
            Some(Ended::WithReason {
                reason: Cow::Borrowed(line),
                stage: None,
            })
        };
        let consoles = picker(
            ended(text::end_connection_lost()),
            PickerStage::Choosing(vec![entry("Den")]),
        );
        let settings = open_settings(&consoles, draft());
        text::show_in(text::marked::MARKED);

        let UiScreen::Consoles { ended: shown, .. } = after_save(&settings, Ok(())) else {
            panic!("the picker shows after a save");
        };

        assert_eq!(shown, ended(text::end_connection_lost()));
    }

    #[test]
    fn each_outcome_lists_the_consoles_again_with_its_line_and_starts_nothing() {
        for (result, line) in [
            (Ok(()), Ended::AskedToTurnOff),
            (
                Err(CommandError::RemoteOff),
                Ended::Told(
                    "The console did not turn off: its remote features are off. Turn them on in its settings, under Devices & connections, Remote features.",
                ),
            ),
            (
                Err(CommandError::Unreachable),
                Ended::Told("The console did not turn off: Xbox Live could not be reached."),
            ),
        ] {
            let told = Some(line);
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
        let context = crate::theme::new_context();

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
            console_type: "XboxSeriesX".to_owned(),
            power_state: "On".to_owned(),
            change: PowerChange::NotAsked,
        }
    }

    #[test]
    fn newer_releases_are_asked_about_over_the_consoles_only() {
        let entries = vec![entry("Living room")];
        for (mut screen, wanted) in [
            (UiScreen::Checking, false),
            (requesting(None).0, false),
            (picker(None, PickerStage::Listing), false),
            (starting(&entries[0]).0, false),
            (picker(None, PickerStage::Choosing(entries.clone())), true),
        ] {
            let context = theme::new_context();
            let mut notes = Notes::default();
            notes.releases.question = Some(crate::question::Question::new());
            let mut texts = Vec::new();
            for _ in 0..2 {
                texts =
                    theme::testing::frame(&context, egui::vec2(1280.0, 720.0), Vec::new(), |ui| {
                        let library = &mut LibraryView::default();
                        let auth = &AuthState::SignedOut;
                        show(
                            ui,
                            &mut screen,
                            auth,
                            None,
                            library,
                            &mut notes,
                            &mut AccountMenu::default(),
                        );
                    });
            }
            let asked = texts.iter().any(|(text, _)| text == "Do not check");
            assert_eq!(asked, wanted, "{screen:?}");
        }
    }

    #[test]
    fn the_note_about_controllers_shows_on_the_consoles_tab_only() {
        for (tab, wanted) in [
            (Tab::Consoles, true),
            (Tab::Library, false),
            (Tab::Friends, false),
            (Tab::Captures, false),
        ] {
            let context = theme::new_context();
            let mut screen = picker(None, PickerStage::Choosing(vec![entry("Living room")]));
            let mut notes = Notes::default();
            notes.controllers.blocked = true;
            let mut library = LibraryView::default();
            library.tab = tab;
            let size = egui::vec2(1280.0, 720.0);
            let texts = theme::testing::frame(&context, size, Vec::new(), |ui| {
                let auth = &AuthState::SignedOut;
                let accounts = &mut AccountMenu::default();
                show(
                    ui,
                    &mut screen,
                    auth,
                    None,
                    &mut library,
                    &mut notes,
                    accounts,
                );
            });
            let told = texts.iter().any(|(text, _)| text == "Copy the command");
            assert_eq!(told, wanted, "{tab:?}");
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
        reason: Cow::Borrowed("The connection to the console failed."),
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
    fn signing_out_from_the_settings_drops_the_sign_in() {
        let settings = settings_over(None, PickerStage::Choosing(vec![entry("Lounge")]));

        assert_eq!(
            after_action(&settings, Action::Settings(SettingsAction::SignOut)),
            (UiScreen::SigningOut, Some(Job::SignOut))
        );
    }

    #[test]
    fn another_tab_leaves_the_settings_only_when_nothing_is_unsaved() {
        let stage = PickerStage::Choosing(vec![entry("Lounge")]);
        let settings = settings_over(Some(LOST), stage.clone());
        assert_eq!(
            leave_settings(&settings),
            Ok(picker(Some(LOST), stage.clone()))
        );

        let mut changed = draft();
        changed.volume = 5;
        let settings = UiScreen::Settings {
            draft: Box::new(changed),
            ended: None,
            stage: stage.clone(),
        };
        match leave_settings(&settings).map_err(|screen| *screen) {
            Err(UiScreen::Settings { draft, .. }) => {
                assert_eq!(draft.failure, Some(text::settings_save_first().into()));
                assert_eq!(draft.volume, 5);
            }
            other => panic!("the changes are lost: {other:?}"),
        }
        let picker = picker(None, stage);
        assert_eq!(leave_settings(&picker), Ok(picker));
    }

    /// Where each text of `wanted` starts when `screen` is drawn in a
    /// 1280 by 720 window, after `prepare` has set up the context, with the
    /// controller's `battery` text.
    fn text_positions(
        mut screen: UiScreen,
        prepare: impl FnOnce(&egui::Context),
        wanted: &[&str],
        battery: Option<&str>,
    ) -> Vec<Option<egui::Pos2>> {
        let context = crate::theme::new_context();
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
                &mut Notes::default(),
                &mut AccountMenu::default(),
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
                &mut Notes::default(),
                &mut AccountMenu::default(),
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
    fn the_tabs_and_the_battery_stay_put_whatever_the_picker_shows() {
        let wanted = ["Consoles", "My library", "Settings", "Controller 60 %"];
        let consoles = vec![entry("Lounge"), entry("Den"), entry("Office")];
        let places: Vec<_> = [
            picker(None, PickerStage::Listing),
            picker(Some(LOST), PickerStage::Choosing(consoles.clone())),
            settings_over(None, PickerStage::Choosing(consoles)),
        ]
        .into_iter()
        .map(|screen| text_positions(screen, |_| {}, &wanted, Some("Controller 60 %")))
        .collect();

        assert!(places[0].iter().all(Option::is_some), "{places:?}");
        assert!(places.iter().all(|place| place == &places[0]), "{places:?}");
        let x: Vec<f32> = places[0].iter().map(|pos| pos.unwrap().x).collect();
        assert!(x.is_sorted(), "{x:?}");
    }

    #[test]
    fn a_cloud_game_starts_with_and_without_consoles_and_not_while_listing() {
        let game = CloudGame {
            title_id: "GAMEONE".to_owned(),
            product_id: "9AAA".to_owned(),
            name: "Contoso Racing".to_owned(),
            art: None,
        };
        let choosing = PickerStage::Choosing(vec![entry("Den")]);
        let none = PickerStage::Failed(text::picker_no_consoles());
        for stage in [choosing, none] {
            let shown = picker(Some(LOST), stage);
            assert!(offers_library(&shown));
            assert_eq!(
                after_action(&shown, Action::PlayInCloud(game.clone())),
                (
                    picker(None, PickerStage::StartingInCloud(game.name.clone())),
                    Some(Job::StartCloudGame(game.clone()))
                )
            );
        }
        let listing = picker(None, PickerStage::Listing);
        assert!(!offers_library(&listing));
        assert_eq!(
            after_action(&listing, Action::PlayInCloud(game)),
            (listing.clone(), None)
        );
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
                sign_in(Some(text::sign_in_not_deleted()), SignInStage::Requesting),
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
                cloud_regions: Vec::new(),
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
            show(
                ui,
                &mut screen,
                &AuthState::SignedOut,
                None,
                &mut library,
                &mut Notes::default(),
                &mut AccountMenu::default(),
            );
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
    fn the_settings_buttons_stay_at_the_bottom_whatever_the_section() {
        let places: Vec<_> = crate::settings_screen::Section::ALL
            .into_iter()
            .map(|section| {
                let mut draft = draft();
                draft.section = section;
                let screen = UiScreen::Settings {
                    draft: Box::new(draft),
                    ended: None,
                    stage: PickerStage::Choosing(vec![entry("Den")]),
                };
                text_positions(screen, |_| {}, &["Save", "Cancel"], None)
            })
            .collect();

        assert!(places[0].iter().all(Option::is_some), "{places:?}");
        assert!(places.iter().all(|place| place == &places[0]), "{places:?}");
    }

    #[test]
    fn a_press_on_the_settings_background_shows_nothing() {
        let check = |section| {
            let mut shown = settings_over(None, PickerStage::Choosing(vec![entry("Lounge")]));
            if let UiScreen::Settings { draft, .. } = &mut shown {
                draft.section = section;
            }
            let mut library = LibraryView::default();
            let size = egui::vec2(1280.0, 720.0);
            crate::theme::testing::only_controls_look_pressed(size, |ui| {
                show(
                    ui,
                    &mut shown,
                    &AuthState::SignedOut,
                    None,
                    &mut library,
                    &mut Notes::default(),
                    &mut AccountMenu::default(),
                );
            });
        };
        // Side by side, as each takes a second or two.
        std::thread::scope(|scope| {
            for section in crate::settings_screen::Section::ALL {
                scope.spawn(move || check(section));
            }
        });
    }

    #[test]
    fn the_clouds_regions_are_asked_for_only_where_they_are_chosen() {
        let stage = PickerStage::Choosing(vec![entry("Lounge")]);
        assert!(!shows_cloud_region(&picker(None, stage.clone())));
        for section in Section::ALL {
            let mut settings = settings_over(None, stage.clone());
            if let UiScreen::Settings { draft, .. } = &mut settings {
                draft.section = section;
            }
            assert_eq!(shows_cloud_region(&settings), section == Section::Network);
        }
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
            after_action(
                &settings,
                Action::Settings(SettingsAction::Refused("No.".into()))
            ),
            (with("No.".into()), None)
        );
        assert_eq!(
            after_save(&settings, Err("The settings could not be saved.".into())),
            with("The settings could not be saved.".into())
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
            action = show(
                ui,
                &mut screen,
                &AuthState::SignedOut,
                None,
                library,
                &mut Notes::default(),
                &mut AccountMenu::default(),
            );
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
        let context = crate::theme::new_context();
        let entries = [entry("Den")];
        let mut library = LibraryView::default();

        let (_, texts) = main_window_frame(&context, &entries, &mut library, Vec::new());
        let shown: Vec<&str> = texts.iter().map(|(text, _)| text.as_str()).collect();
        assert!(shown.contains(&"Select"), "{shown:?}");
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
        assert!(shown.contains(&"Search"), "{shown:?}");
        assert!(shown.contains(&text::library_no_games()), "{shown:?}");
        let tab = texts.iter().find(|(text, _)| text == "Consoles").unwrap().1;
        let (action, _) =
            main_window_frame(&context, &entries, &mut library, click_at(tab.center()));
        assert_eq!(action, Some(Action::ShowTab(Tab::Consoles)));
    }

    #[test]
    fn the_friends_show_only_on_their_tab_of_the_picker() {
        let choosing = picker(None, PickerStage::Choosing(vec![entry("Den")]));
        let mut library = LibraryView::default();
        for (tab, shown) in [
            (Tab::Consoles, false),
            (Tab::Library, false),
            (Tab::Friends, true),
        ] {
            library.tab = tab;
            assert_eq!(shows_friends(&choosing, &library), shown, "{tab:?}");
        }
        assert!(!shows_friends(&UiScreen::Checking, &library));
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
