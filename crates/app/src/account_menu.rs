//! The list of accounts over the main window (#286): to switch to one, add
//! one, or sign one out.

use crate::{
    accounts::{AccountId, Accounts},
    main_frame, settings_screen, text, theme,
};

/// The list's width, in points.
const WIDTH: f32 = 620.0;
/// The room for the buttons of an account beside its name.
const BESIDE_NAME: f32 = 260.0;

/// What the user did with the accounts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum AccountAction {
    /// Asked for the list.
    Open,
    Switch(AccountId),
    Add,
    /// Confirmed that this account is signed out.
    SignOut(AccountId),
    /// Left the sign-in of an account that was being added.
    StopAdding,
}

/// The accounts as the window shows them, and the list while it is open.
#[derive(Default)]
pub(crate) struct AccountMenu {
    accounts: Vec<(AccountId, Option<String>)>,
    used: Option<AccountId>,
    open: bool,
    /// Whether the first button still has to take the focus.
    focus: bool,
    /// The account that "Sign out" was pressed for, until it is confirmed.
    signing_out: Option<AccountId>,
    /// Why the last change was not made.
    failure: Option<&'static str>,
}

impl AccountMenu {
    /// Takes the list from `accounts`, of which the window uses `used`.
    pub(crate) fn follow(&mut self, accounts: &Accounts, used: &AccountId) {
        self.accounts.clear();
        self.accounts.extend(
            accounts
                .all()
                .iter()
                .map(|account| (account.id.clone(), account.gamertag.clone())),
        );
        self.used = Some(used.clone());
    }

    /// The name of the account in use, for the header; none before the
    /// window has an account.
    pub(crate) fn name(&self) -> Option<&str> {
        let used = self.used.as_ref()?;
        let (_, gamertag) = self.accounts.iter().find(|(id, _)| id == used)?;
        Some(gamertag.as_deref().unwrap_or(text::accounts_unnamed()))
    }

    /// What the sign-in offers besides the code: to go back from adding an
    /// account, or to use another one.
    pub(crate) fn beside_sign_in(&self) -> Option<(&'static str, AccountAction)> {
        if self.used.is_some() && self.name().is_none() {
            Some((text::button_cancel(), AccountAction::StopAdding))
        } else if self.accounts.len() > 1 {
            Some((text::accounts_switch(), AccountAction::Open))
        } else {
            None
        }
    }

    pub(crate) fn open(&mut self) {
        self.open = true;
        self.focus = true;
        self.signing_out = None;
        self.failure = None;
    }

    pub(crate) fn close(&mut self) {
        self.open = false;
    }

    pub(crate) fn is_open(&self) -> bool {
        self.open
    }

    pub(crate) fn failed(&mut self, why: &'static str) {
        self.failure = Some(why);
        self.signing_out = None;
    }

    /// Draws the list while it is open.
    pub(crate) fn show(&mut self, ui: &egui::Ui) -> Option<AccountAction> {
        if !self.open {
            return None;
        }
        let mut action = None;
        // Escape, or B on a controller, goes back one step.
        let mut closed = false;
        let back = settings_screen::back_pressed(ui);
        // Not for the screen beneath, nor are the keys that change its tab.
        ui.input_mut(|input| {
            for key in [
                egui::Key::Escape,
                main_frame::PREVIOUS_TAB,
                main_frame::NEXT_TAB,
            ] {
                input.consume_key(egui::Modifiers::NONE, key);
            }
        });
        if back && self.signing_out.take().is_none() {
            closed = true;
        }
        let window = ui.ctx().content_rect().size();
        let modal = egui::Modal::new(egui::Id::unique("accounts"))
            .frame(theme::over_video().inner_margin(28))
            .show(ui.ctx(), |ui| {
                ui.set_width(WIDTH.min(window.x - 80.0));
                ui.label(theme::semibold(text::accounts_title(), theme::HEADING));
                ui.add_space(8.0);
                egui::ScrollArea::vertical()
                    .id_salt("accounts")
                    .max_height((window.y - 330.0).max(120.0))
                    .show(ui, |ui| {
                        for (id, gamertag) in self.accounts.clone() {
                            let name = gamertag.as_deref().unwrap_or(text::accounts_unnamed());
                            action = self.row(ui, &id, name).or(action.take());
                        }
                    });
                if let Some(failure) = self.failure {
                    ui.add(egui::Label::new(failure).wrap());
                }
                ui.add_space(8.0);
                ui.add(egui::Label::new(theme::quiet(text::accounts_no_lock())).wrap());
                ui.add_space(16.0);
                ui.horizontal(|ui| {
                    let close = ui.add(theme::main_button(text::button_close()));
                    if std::mem::take(&mut self.focus) {
                        close.request_focus();
                    }
                    closed |= close.clicked();
                    if ui.button(text::accounts_add()).clicked() {
                        action = Some(AccountAction::Add);
                    }
                });
            });
        if closed || modal.backdrop_response.clicked() {
            self.close();
        }
        action
    }

    fn row(&mut self, ui: &mut egui::Ui, id: &AccountId, name: &str) -> Option<AccountAction> {
        let mut action = None;
        let asked = self.signing_out.as_ref() == Some(id);
        let used = self.used.as_ref() == Some(id);
        ui.push_id(id.as_str(), |ui| {
            ui.horizontal(|ui| {
                ui.set_min_height(theme::CONTROL + 8.0);
                let room = (ui.available_width() - BESIDE_NAME).max(80.0);
                ui.allocate_ui_with_layout(
                    egui::vec2(room, theme::CONTROL),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.set_min_width(room);
                        ui.add(egui::Label::new(name).truncate());
                    },
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if asked {
                        if ui.button(text::button_cancel()).clicked() {
                            self.signing_out = None;
                        }
                        let sure = theme::danger_button(text::button_sign_out());
                        if ui.add(sure).clicked() {
                            action = Some(AccountAction::SignOut(id.clone()));
                        }
                        return;
                    }
                    if ui.button(text::button_sign_out()).clicked() {
                        self.signing_out = Some(id.clone());
                    }
                    if used {
                        ui.label(theme::quiet(text::accounts_in_use()));
                    } else if ui.button(text::accounts_use()).clicked() {
                        action = Some(AccountAction::Switch(id.clone()));
                    }
                });
            });
        });
        action
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{accounts, state_file::tests::NewFolder};

    const SIZE: egui::Vec2 = egui::vec2(1280.0, 720.0);

    fn click(at: egui::Pos2) -> Vec<egui::Event> {
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        vec![egui::Event::PointerMoved(at), button(true), button(false)]
    }

    /// The list open over a window, with "One" and "Two", which is in use.
    struct Shown {
        context: egui::Context,
        menu: AccountMenu,
        accounts: Accounts,
        _folder: NewFolder,
    }

    impl Shown {
        fn new(name: &str) -> Self {
            let folder = NewFolder::new(name);
            let accounts = accounts::tests::two(&folder);
            let mut menu = AccountMenu::default();
            menu.follow(&accounts, accounts.current());
            menu.open();
            let mut shown = Self {
                context: theme::new_context(),
                menu,
                accounts,
                _folder: folder,
            };
            for _ in 0..3 {
                shown.frame(Vec::new());
            }
            shown
        }

        fn frame(
            &mut self,
            events: Vec<egui::Event>,
        ) -> (Option<AccountAction>, Vec<(String, egui::Rect)>) {
            let mut action = None;
            let menu = &mut self.menu;
            let texts = theme::testing::frame(&self.context, SIZE, events, |ui| {
                action = menu.show(ui).or(action.take());
            });
            (action, texts)
        }

        /// Clicks the text `label` nearest the line of `beside`.
        fn press(&mut self, label: &str, beside: &str) -> Option<AccountAction> {
            let (_, texts) = self.frame(Vec::new());
            let line = |wanted: &str| {
                let found = texts.iter().find(|(text, _)| text == wanted);
                found.unwrap_or_else(|| panic!("no {wanted}: {texts:?}")).1
            };
            let y = line(beside).center().y;
            let at = texts
                .iter()
                .filter(|(text, _)| text == label)
                .map(|(_, rect)| rect.center())
                .min_by(|a, b| (a.y - y).abs().total_cmp(&(b.y - y).abs()))
                .unwrap_or_else(|| panic!("no {label}: {texts:?}"));
            self.frame(click(at)).0
        }
    }

    #[test]
    fn the_other_account_can_be_switched_to_and_the_one_in_use_is_marked() {
        let mut shown = Shown::new("menu-switch");
        assert_eq!(shown.menu.name(), Some("Two"));
        let one = shown.accounts.all()[0].id.clone();

        let (_, texts) = shown.frame(Vec::new());
        assert_eq!(texts.iter().filter(|(text, _)| text == "Use").count(), 1);
        assert!(texts.iter().any(|(text, _)| text == "In use"));

        assert_eq!(shown.press("Use", "One"), Some(AccountAction::Switch(one)));
    }

    #[test]
    fn signing_out_asks_first() {
        let mut shown = Shown::new("menu-out");
        let one = shown.accounts.all()[0].id.clone();

        assert_eq!(shown.press("Sign out", "One"), None);
        assert_eq!(shown.press("Cancel", "One"), None);
        assert_eq!(shown.press("Sign out", "One"), None);
        assert_eq!(
            shown.press("Sign out", "One"),
            Some(AccountAction::SignOut(one))
        );
    }

    #[test]
    fn adding_says_that_there_is_no_lock_and_escape_closes() {
        let mut shown = Shown::new("menu-add");
        let (_, texts) = shown.frame(Vec::new());
        assert!(texts.iter().any(|(text, _)| text.starts_with("Anyone")));
        assert_eq!(
            shown.press("Add account", "Add account"),
            Some(AccountAction::Add)
        );

        shown.frame(crate::ui_pad::events_for_key(egui::Key::Escape));

        assert!(!shown.menu.is_open());
    }

    #[test]
    fn the_sign_in_can_be_left_only_with_another_account_to_go_to() {
        let mut shown = Shown::new("menu-beside");
        let action = |menu: &AccountMenu| menu.beside_sign_in().map(|(_, action)| action);
        assert_eq!(action(&shown.menu), Some(AccountAction::Open));

        let new = shown.accounts.add().unwrap();
        shown.menu.follow(&shown.accounts, &new);
        assert_eq!(action(&shown.menu), Some(AccountAction::StopAdding));
        assert_eq!(shown.menu.name(), None);

        assert_eq!(action(&AccountMenu::default()), None);
    }
}
