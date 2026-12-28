//! The accounts that the client is signed in with (#286): which there are,
//! which is in use, and where the sign-in and the data of each are kept.
//!
//! The first account has the places that the client used when it knew only
//! one, so nothing had to be moved. Each other one has a random ID, which
//! names its entry in the credential store and its folder.

use std::{
    fmt, io,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};
use seriousx_auth::{CredentialStore, Identity, StoreError};

use crate::{library, state_file, store, user_dirs};

/// The file of the list, in the client's state folder.
const FILE_NAME: &str = "accounts.json";
/// The folder with a folder for each account but the first.
const FOLDER: &str = "accounts";
const FIRST: &str = "first";

/// The name of an account in the client. It says nothing about the user.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct AccountId(String);

impl AccountId {
    fn first() -> Self {
        Self(FIRST.to_owned())
    }

    fn random() -> Self {
        Self(uuid::Uuid::new_v4().simple().to_string())
    }

    pub(crate) fn is_first(&self) -> bool {
        self.0 == FIRST
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

/// Only what this module makes is taken: it goes into the name of a file.
impl TryFrom<String> for AccountId {
    type Error = &'static str;

    fn try_from(id: String) -> Result<Self, Self::Error> {
        let random = id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit());
        if random || id == FIRST {
            Ok(Self(id))
        } else {
            Err("not the ID of an account")
        }
    }
}

impl From<AccountId> for String {
    fn from(id: AccountId) -> Self {
        id.0
    }
}

impl fmt::Debug for AccountId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(if self.is_first() { FIRST } else { "another" })
    }
}

/// An account. The user ID and the gamertag name the user, so they are
/// never logged.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Account {
    pub(crate) id: AccountId,
    /// Tells whether a new sign-in is for an account that is here already.
    #[serde(default)]
    xuid: Option<String>,
    #[serde(default)]
    pub(crate) gamertag: Option<String>,
}

impl Account {
    fn new(id: AccountId, identity: Option<Identity>) -> Self {
        let (xuid, gamertag) = match identity {
            Some(identity) => (Some(identity.xuid), identity.gamertag),
            None => (None, None),
        };
        Self { id, xuid, gamertag }
    }
}

#[derive(Clone, Serialize, Deserialize)]
struct Kept {
    current: AccountId,
    accounts: Vec<Account>,
    /// The account that the user is adding. Left by a client that was
    /// stopped meanwhile, whose sign-in is then deleted.
    #[serde(default)]
    adding: Option<AccountId>,
}

impl Default for Kept {
    fn default() -> Self {
        Self {
            current: AccountId::first(),
            accounts: vec![Account::new(AccountId::first(), None)],
            adding: None,
        }
    }
}

/// The list of accounts could not be changed.
#[derive(Debug, thiserror::Error)]
pub enum AccountsError {
    #[error("the sign-in of the account could not be moved or deleted")]
    Store(#[from] StoreError),
    #[error("the list of accounts could not be written")]
    List(#[from] io::Error),
    #[error("the system names no folder for the list of accounts")]
    NoFolder,
    /// No account of that name, or several.
    #[error("no account has that name (see `seriousx accounts`)")]
    Unknown,
}

/// Opens the place of an account's sign-in.
type Stores = Box<dyn Fn(&AccountId) -> Result<Box<dyn CredentialStore>, StoreError> + Send>;

pub struct Accounts {
    /// The client's state folder, if the system names one. Without it there
    /// is only the first account, and nothing is kept.
    folder: Option<PathBuf>,
    stores: Stores,
    kept: Kept,
}

impl Accounts {
    /// The accounts of the user.
    pub fn open() -> Self {
        let folder = user_dirs::user_state_dir(user_dirs::environment);
        Self::open_in(
            folder.map(|folder| folder.join("seriousx")),
            Box::new(|id| store::open_store_for(id).map(|opened| opened.store)),
        )
    }

    fn open_in(folder: Option<PathBuf>, stores: Stores) -> Self {
        let mut kept = folder
            .as_ref()
            .map(|folder| state_file::load::<Kept>(&file_in(folder)))
            .unwrap_or_default();
        if kept.accounts.is_empty() {
            kept = Kept::default();
        }
        if !kept.accounts.iter().any(|known| known.id == kept.current) {
            kept.current = kept.accounts[0].id.clone();
        }
        let mut accounts = Self {
            folder,
            stores,
            kept,
        };
        accounts.stop_adding();
        accounts
    }

    /// The accounts, in the order they were added. Never empty.
    pub(crate) fn all(&self) -> &[Account] {
        &self.kept.accounts
    }

    pub(crate) fn current(&self) -> &AccountId {
        &self.kept.current
    }

    /// The account with this gamertag, whatever its case.
    pub(crate) fn named(&self, gamertag: &str) -> Result<&Account, AccountsError> {
        let mut named = self.kept.accounts.iter().filter(|account| {
            let name = account.gamertag.as_deref().unwrap_or_default();
            name.to_lowercase() == gamertag.trim().to_lowercase()
        });
        match (named.next(), named.next()) {
            (Some(account), None) => Ok(account),
            _ => Err(AccountsError::Unknown),
        }
    }

    /// Writes the gamertags, with a star at the account in use.
    pub(crate) fn write(&self, out: &mut impl io::Write) -> io::Result<()> {
        for account in &self.kept.accounts {
            let mark = if account.id == self.kept.current {
                '*'
            } else {
                ' '
            };
            let name = account
                .gamertag
                .as_deref()
                .unwrap_or("(name not known yet)");
            writeln!(out, "{mark} {name}")?;
        }
        Ok(())
    }

    /// Where the data of the account `id` is kept, such as its library.
    pub(crate) fn folder_of(&self, id: &AccountId) -> Option<PathBuf> {
        let folder = self.folder.as_ref()?;
        Some(if id.is_first() {
            folder.clone()
        } else {
            folder.join(FOLDER).join(id.as_str())
        })
    }

    /// Uses the account `id` from now on, also at the next start.
    pub(crate) fn choose(&mut self, id: &AccountId) -> Result<(), AccountsError> {
        if !self.kept.accounts.iter().any(|known| known.id == *id) {
            return Err(AccountsError::Unknown);
        }
        self.change(|kept| kept.current = id.clone())
    }

    /// The ID for an account that the user begins to add. It is in the list
    /// once [`Self::settle`] is told that it is signed in.
    pub(crate) fn add(&mut self) -> Result<AccountId, AccountsError> {
        if self.folder.is_none() {
            return Err(AccountsError::NoFolder);
        }
        self.stop_adding();
        let id = AccountId::random();
        self.change(|kept| kept.adding = Some(id.clone()))?;
        Ok(id)
    }

    /// Drops the account that was being added, with its sign-in if it has
    /// one. A failure is only logged.
    pub(crate) fn stop_adding(&mut self) {
        let Some(id) = self.kept.adding.clone() else {
            return;
        };
        let deleted = (self.stores)(&id).and_then(|store| store.delete());
        if let Err(error) = deleted
            .map_err(AccountsError::from)
            .and_then(|()| self.change(|kept| kept.adding = None))
        {
            tracing::warn!(%error, "an account that was not added could not be dropped");
        }
    }

    /// Notes that the account `id` is signed in, as `identity` when that is
    /// known. Gives the account that the sign-in is for: another than `id`
    /// when the user signed in to another, whose place the sign-in is then
    /// moved to. The caller goes on with that one.
    ///
    /// When [`Self::belongs_elsewhere`] says that the sign-in is to be moved,
    /// the manager that signed in must have left before.
    pub(crate) fn settle(
        &mut self,
        id: &AccountId,
        identity: Option<Identity>,
    ) -> Result<AccountId, AccountsError> {
        let target = self.place_for(id, identity.as_ref());
        if target != *id {
            let from = (self.stores)(id)?;
            if let Some(token) = from.load()? {
                (self.stores)(&target)?.save(&token)?;
            }
        }
        self.change(|kept| {
            match kept.accounts.iter_mut().find(|known| known.id == target) {
                Some(known) => {
                    if identity.is_some() {
                        *known = Account::new(target.clone(), identity);
                    }
                }
                None => kept.accounts.push(Account::new(target.clone(), identity)),
            }
            kept.current = target.clone();
            if target == *id {
                kept.adding = None;
            }
        })?;
        if target != *id {
            if self.kept.adding.as_ref() == Some(id) {
                self.stop_adding();
            } else {
                (self.stores)(id)?.delete()?;
            }
        }
        Ok(target)
    }

    /// Whether the sign-in of the account `id` turned out to be another
    /// account's.
    pub(crate) fn belongs_elsewhere(&self, id: &AccountId, identity: &Identity) -> bool {
        let known = self.kept.accounts.iter().find(|known| known.id == *id);
        match known {
            Some(known) => known
                .xuid
                .as_ref()
                .is_some_and(|xuid| *xuid != identity.xuid),
            None => self.with_xuid(&identity.xuid).is_some(),
        }
    }

    fn with_xuid(&self, xuid: &str) -> Option<&Account> {
        let mut accounts = self.kept.accounts.iter();
        accounts.find(|known| known.xuid.as_deref() == Some(xuid))
    }

    fn place_for(&self, id: &AccountId, identity: Option<&Identity>) -> AccountId {
        match identity {
            Some(identity) if self.belongs_elsewhere(id, identity) => self
                .with_xuid(&identity.xuid)
                .map_or_else(AccountId::random, |known| known.id.clone()),
            _ => id.clone(),
        }
    }

    /// Whether `identity` is not yet what the list says of the account `id`,
    /// such as a new gamertag.
    pub(crate) fn is_news(&self, id: &AccountId, identity: &Identity) -> bool {
        let known = self.kept.accounts.iter().find(|known| known.id == *id);
        known.is_none_or(|known| {
            known.xuid.as_ref() != Some(&identity.xuid) || known.gamertag != identity.gamertag
        })
    }

    /// Deletes the sign-in of the account `id`, and what is kept of it.
    /// Gives whether that was the one in use: then the next in the list is.
    pub(crate) fn sign_out(&mut self, id: &AccountId) -> Result<bool, AccountsError> {
        (self.stores)(id)?.delete()?;
        self.clear(id);
        let was_current = self.kept.current == *id;
        self.change(|kept| {
            kept.accounts.retain(|known| known.id != *id);
            if kept.accounts.is_empty() {
                kept.accounts = Kept::default().accounts;
            }
            if was_current {
                kept.current = kept.accounts[0].id.clone();
            }
        })?;
        Ok(was_current)
    }

    /// Deletes what is kept of the account `id`. A failure is only logged.
    fn clear(&self, id: &AccountId) {
        let Some(folder) = self.folder_of(id) else {
            return;
        };
        if id.is_first() {
            // The folder holds what is not the account's too.
            library::clear_account(&folder);
        } else if let Err(error) = state_file::delete_folder(&folder) {
            tracing::warn!(kind = ?error.kind(), "the data of an account could not be deleted");
        }
    }

    /// Changes the list, unless it cannot be written.
    fn change(&mut self, change: impl FnOnce(&mut Kept)) -> Result<(), AccountsError> {
        let mut kept = self.kept.clone();
        change(&mut kept);
        if let Some(folder) = &self.folder {
            state_file::save(&file_in(folder), &kept)?;
        }
        self.kept = kept;
        Ok(())
    }
}

fn file_in(folder: &Path) -> PathBuf {
    folder.join(FILE_NAME)
}

#[cfg(test)]
pub(crate) mod tests {
    use std::{
        collections::HashMap,
        fs,
        sync::{Arc, Mutex},
    };

    use seriousx_auth::Secret;

    use super::*;
    use crate::state_file::tests::NewFolder;

    /// The sign-ins by account, and whether deleting fails.
    #[derive(Clone, Default)]
    struct Tokens(Arc<Mutex<(HashMap<String, String>, bool)>>);

    struct OneToken(Tokens, String);

    impl CredentialStore for OneToken {
        fn save(&self, token: &Secret) -> Result<(), StoreError> {
            let mut held = self.0.0.lock().unwrap();
            held.0.insert(self.1.clone(), token.expose().to_owned());
            Ok(())
        }

        fn load(&self) -> Result<Option<Secret>, StoreError> {
            let held = self.0.0.lock().unwrap();
            Ok(held
                .0
                .get(&self.1)
                .map(|token| Secret::new(token.clone()).unwrap()))
        }

        fn delete(&self) -> Result<(), StoreError> {
            let mut held = self.0.0.lock().unwrap();
            if held.1 {
                return Err(StoreError::Unexpected {
                    condition: "a test failure",
                });
            }
            held.0.remove(&self.1);
            Ok(())
        }
    }

    impl Tokens {
        fn of(&self, id: &AccountId) -> Option<String> {
            self.0.lock().unwrap().0.get(id.as_str()).cloned()
        }

        fn put(&self, id: &AccountId, token: &str) {
            let mut held = self.0.lock().unwrap();
            held.0.insert(id.as_str().to_owned(), token.to_owned());
        }

        fn count(&self) -> usize {
            self.0.lock().unwrap().0.len()
        }

        fn open(&self, folder: &NewFolder) -> Accounts {
            let tokens = self.clone();
            Accounts::open_in(
                Some(folder.0.clone()),
                Box::new(move |id| {
                    Ok(Box::new(OneToken(tokens.clone(), id.as_str().to_owned())) as Box<_>)
                }),
            )
        }
    }

    fn identity(xuid: &str, gamertag: &str) -> Identity {
        Identity {
            xuid: xuid.to_owned(),
            gamertag: Some(gamertag.to_owned()),
        }
    }

    fn names(accounts: &Accounts) -> Vec<&str> {
        let all = accounts.all().iter();
        all.map(|account| account.gamertag.as_deref().unwrap_or("-"))
            .collect()
    }

    /// The accounts "One", the first, and "Two", which is in use.
    pub(crate) fn two(folder: &NewFolder) -> Accounts {
        signed_in_twice(folder, &Tokens::default())
    }

    /// The same, with sign-ins that cannot be deleted.
    pub(crate) fn two_that_stay(folder: &NewFolder) -> Accounts {
        let tokens = Tokens::default();
        let accounts = signed_in_twice(folder, &tokens);
        tokens.0.lock().unwrap().1 = true;
        accounts
    }

    fn signed_in_twice(folder: &NewFolder, tokens: &Tokens) -> Accounts {
        let mut accounts = tokens.open(folder);
        let first = accounts.current().clone();
        tokens.put(&first, "token-one");
        accounts.settle(&first, Some(identity("1", "One"))).unwrap();
        let second = accounts.add().unwrap();
        tokens.put(&second, "token-two");
        let settled = accounts.settle(&second, Some(identity("2", "Two")));
        assert!(settled.unwrap() == second);
        accounts
    }

    #[test]
    fn the_sign_in_and_the_data_of_an_earlier_version_are_the_first_accounts() {
        let folder = NewFolder::new("accounts-first");
        let accounts = Tokens::default().open(&folder);

        assert!(accounts.current().is_first());
        assert_eq!(accounts.all().len(), 1);
        assert_eq!(
            accounts.folder_of(accounts.current()),
            Some(folder.0.clone())
        );
        assert!(!folder.0.exists(), "nothing is written before it is needed");
    }

    #[test]
    fn two_accounts_are_kept_and_the_one_used_last_is_used_again() {
        let folder = NewFolder::new("accounts-two");
        let tokens = Tokens::default();
        let mut accounts = signed_in_twice(&folder, &tokens);
        assert_eq!(names(&accounts), ["One", "Two"]);
        let ids: Vec<_> = accounts.all().iter().map(|a| a.id.clone()).collect();
        assert_ne!(accounts.folder_of(&ids[0]), accounts.folder_of(&ids[1]));

        accounts.choose(&ids[0]).unwrap();

        let accounts = tokens.open(&folder);
        assert!(*accounts.current() == ids[0]);
        assert_eq!(names(&accounts), ["One", "Two"]);
        assert_eq!(tokens.of(&ids[0]).as_deref(), Some("token-one"));
        assert_eq!(tokens.of(&ids[1]).as_deref(), Some("token-two"));
    }

    #[test]
    fn an_account_that_is_not_added_leaves_nothing() {
        let folder = NewFolder::new("accounts-cancel");
        let tokens = Tokens::default();
        let mut accounts = signed_in_twice(&folder, &tokens);
        let current = accounts.current().clone();
        let third = accounts.add().unwrap();
        tokens.put(&third, "token-three");

        accounts.stop_adding();

        assert_eq!(names(&accounts), ["One", "Two"]);
        assert!(*accounts.current() == current);
        assert_eq!(tokens.of(&third), None);
    }

    #[test]
    fn a_client_that_was_stopped_while_adding_drops_the_sign_in() {
        let folder = NewFolder::new("accounts-stopped");
        let tokens = Tokens::default();
        let mut accounts = signed_in_twice(&folder, &tokens);
        let third = accounts.add().unwrap();
        tokens.put(&third, "token-three");
        drop(accounts);

        let accounts = tokens.open(&folder);

        assert_eq!(names(&accounts), ["One", "Two"]);
        assert_eq!(tokens.count(), 2);
    }

    #[test]
    fn adding_an_account_that_is_there_renews_its_sign_in() {
        let folder = NewFolder::new("accounts-again");
        let tokens = Tokens::default();
        let mut accounts = signed_in_twice(&folder, &tokens);
        let first = accounts.all()[0].id.clone();
        let third = accounts.add().unwrap();
        tokens.put(&third, "token-new");

        let again = identity("1", "One");
        assert!(accounts.belongs_elsewhere(&third, &again));
        let settled = accounts.settle(&third, Some(again)).unwrap();

        assert!(settled == first && *accounts.current() == first);
        assert_eq!(names(&accounts), ["One", "Two"]);
        assert_eq!(tokens.of(&first).as_deref(), Some("token-new"));
        assert_eq!(tokens.count(), 2);
    }

    #[test]
    fn a_new_code_used_for_another_account_does_not_take_over_the_data() {
        let folder = NewFolder::new("accounts-other");
        let tokens = Tokens::default();
        let mut accounts = signed_in_twice(&folder, &tokens);
        let first = accounts.all()[0].id.clone();
        accounts.choose(&first).unwrap();
        // The first account asked for a code, and was given a third's.
        tokens.put(&first, "token-three");

        let settled = accounts
            .settle(&first, Some(identity("3", "Three")))
            .unwrap();

        assert!(settled != first);
        assert_eq!(names(&accounts), ["One", "Two", "Three"]);
        assert_eq!(tokens.of(&first), None);
        assert_eq!(tokens.of(&settled).as_deref(), Some("token-three"));
    }

    #[test]
    fn a_new_gamertag_is_taken_over() {
        let folder = NewFolder::new("accounts-renamed");
        let mut accounts = two(&folder);
        let current = accounts.current().clone();
        assert!(!accounts.is_news(&current, &identity("2", "Two")));
        let renamed = identity("2", "Deux");
        assert!(accounts.is_news(&current, &renamed));

        assert!(accounts.settle(&current, Some(renamed)).unwrap() == current);

        assert_eq!(names(&accounts), ["One", "Deux"]);
    }

    #[test]
    fn signing_out_of_one_leaves_the_other_whole() {
        let folder = NewFolder::new("accounts-out");
        let tokens = Tokens::default();
        let mut accounts = signed_in_twice(&folder, &tokens);
        let ids: Vec<_> = accounts.all().iter().map(|a| a.id.clone()).collect();
        for id in &ids {
            let mine = accounts.folder_of(id).unwrap();
            state_file::save(&mine.join("library-marks.json"), &0).unwrap();
        }
        let marks = |accounts: &Accounts, id| {
            let folder = accounts.folder_of(id).unwrap();
            folder.join("library-marks.json").exists()
        };

        assert!(!accounts.sign_out(&ids[0]).unwrap());
        assert!(!marks(&accounts, &ids[0]) && marks(&accounts, &ids[1]));
        assert_eq!(tokens.of(&ids[1]).as_deref(), Some("token-two"));
        assert_eq!(names(&accounts), ["Two"]);

        assert!(accounts.sign_out(&ids[1]).unwrap());
        assert!(!marks(&accounts, &ids[1]));
        assert_eq!(tokens.count(), 0);
        // As on a new computer.
        assert!(accounts.current().is_first());
        assert_eq!(names(&accounts), ["-"]);
    }

    #[test]
    fn a_sign_in_that_cannot_be_deleted_stays_in_the_list() {
        let folder = NewFolder::new("accounts-kept");
        let tokens = Tokens::default();
        let mut accounts = signed_in_twice(&folder, &tokens);
        tokens.0.lock().unwrap().1 = true;
        let current = accounts.current().clone();

        assert!(accounts.sign_out(&current).is_err());

        assert_eq!(names(&accounts), ["One", "Two"]);
    }

    #[test]
    fn a_name_finds_one_account() {
        let folder = NewFolder::new("accounts-named");
        let accounts = two(&folder);

        assert_eq!(
            accounts.named(" two ").unwrap().gamertag.as_deref(),
            Some("Two")
        );
        assert!(accounts.named("Three").is_err());
        assert!(accounts.named("").is_err());
    }

    #[test]
    fn an_id_that_could_leave_the_folder_is_refused() {
        for id in ["../../etc", "", "FIRST", "0123"] {
            assert!(AccountId::try_from(id.to_owned()).is_err(), "{id}");
        }
        let id = AccountId::random();
        assert!(AccountId::try_from(id.as_str().to_owned()).unwrap() == id);
    }

    #[test]
    fn nothing_that_names_the_user_is_written_for_the_log() {
        assert_eq!(format!("{:?}", AccountId::random()), "another");
    }

    #[test]
    fn a_list_that_cannot_be_read_gives_the_first_account() {
        let folder = NewFolder::new("accounts-broken");
        fs::create_dir_all(&folder.0).unwrap();
        fs::write(file_in(&folder.0), r#"{"current":"../x","accounts":[]}"#).unwrap();

        let accounts = Tokens::default().open(&folder);

        assert!(accounts.current().is_first());
    }
}
