//! The refresh token in a file that is encrypted with a key made from the
//! desktop's secret for the app (#297).
//!
//! The file is the four letters of its form, a nonce, and the token with its
//! tag, by AES-256-GCM. The name of the file is bound to it, so that the file
//! of one account is not taken for that of another.

use std::path::PathBuf;

use aws_lc_rs::{
    aead::{AES_256_GCM, Aad, NONCE_LEN, Nonce, RandomizedNonceKey},
    hkdf::{HKDF_SHA256, Salt},
};
use zeroize::Zeroizing;

use crate::{
    credential_store::{CredentialStore, StoreError},
    file_store::FileStore,
    portal_secret::PortalSecret,
    secret::Secret,
};

const FILE_NAME: &str = "sealed-refresh-token";
/// The form of the file. Another form gets other letters.
const FORM: &[u8; 4] = b"SXR1";
const KEY_BYTES: usize = 32;
/// What the key is for, so that the portal's secret can make other keys.
const KEY_SALT: &[u8] = b"seriousx";
const KEY_USE: &[u8] = b"refresh token file, AES-256-GCM, 1";

/// Stores the refresh token in one encrypted file of a directory.
pub struct SealedStore {
    file: FileStore,
    /// Bound to the content.
    name: String,
    key: RandomizedNonceKey,
}

impl SealedStore {
    /// `directory` holds the file. `id` names one of several sign-ins (#286),
    /// and must be fit for the name of a file; none is the first.
    pub fn new(
        directory: PathBuf,
        id: Option<&str>,
        secret: &PortalSecret,
    ) -> Result<Self, StoreError> {
        let name = match id {
            Some(id) => format!("{FILE_NAME}-{id}"),
            None => FILE_NAME.to_owned(),
        };
        let mut key = Zeroizing::new([0; KEY_BYTES]);
        Salt::new(HKDF_SHA256, KEY_SALT)
            .extract(secret.bytes())
            .expand(&[KEY_USE], HKDF_SHA256)
            .and_then(|made| made.fill(key.as_mut()))
            .map_err(|_| unexpected("no key could be made"))?;
        Ok(Self {
            file: FileStore::named(directory, &name),
            name,
            key: RandomizedNonceKey::new(&AES_256_GCM, key.as_ref())
                .map_err(|_| unexpected("no key could be made"))?,
        })
    }

    /// The token in `sealed`; none when it was not made with this key for
    /// this file, or was changed.
    fn open(&self, sealed: &[u8]) -> Option<Secret> {
        let sealed = sealed.strip_prefix(FORM)?;
        let (nonce, content) = sealed.split_at_checked(NONCE_LEN)?;
        let nonce = Nonce::try_assume_unique_for_key(nonce).ok()?;
        let mut content = Zeroizing::new(content.to_vec());
        let token = self
            .key
            .open_in_place(nonce, Aad::from(self.name.as_bytes()), &mut content)
            .ok()?;
        Secret::new(str::from_utf8(token).ok()?.to_owned()).ok()
    }
}

impl CredentialStore for SealedStore {
    fn save(&self, refresh_token: &Secret) -> Result<(), StoreError> {
        let mut content = refresh_token.expose().as_bytes().to_vec();
        // The nonce is a new random one each time.
        let nonce = self
            .key
            .seal_in_place_append_tag(Aad::from(self.name.as_bytes()), &mut content)
            .map_err(|_| unexpected("the sign-in could not be encrypted"))?;
        let sealed = [FORM.as_slice(), nonce.as_ref(), &content].concat();
        self.file.save_bytes(&sealed)
    }

    /// A file that cannot be read counts as none, so that the user signs in
    /// again: the keyring that held the desktop's secret can be a new one.
    fn load(&self) -> Result<Option<Secret>, StoreError> {
        let Some(sealed) = self.file.load_bytes()? else {
            return Ok(None);
        };
        let token = self.open(&sealed);
        if token.is_none() {
            tracing::warn!("the encrypted sign-in could not be read, so a new one is needed");
        }
        Ok(token)
    }

    fn delete(&self) -> Result<(), StoreError> {
        self.file.delete()
    }
}

fn unexpected(condition: &'static str) -> StoreError {
    StoreError::Unexpected { condition }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    const TOKEN: &str = "fake-refresh-token-one";

    /// A directory of its own for one test, removed when the test ends.
    struct TestDir(PathBuf);

    impl TestDir {
        fn new(name: &str) -> Self {
            let path =
                std::env::temp_dir().join(format!("seriousx-sealed-{}-{name}", std::process::id()));
            let _ = fs::remove_dir_all(&path);
            Self(path)
        }

        fn store(&self, id: Option<&str>, secret: u8) -> SealedStore {
            let secret = PortalSecret::from_bytes(&[secret; 64]);
            SealedStore::new(self.0.clone(), id, &secret).unwrap()
        }

        fn file(&self, name: &str) -> PathBuf {
            self.0.join(name)
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn token() -> Secret {
        Secret::new(TOKEN.to_owned()).unwrap()
    }

    fn loaded(store: &SealedStore) -> Option<String> {
        let token = store.load().unwrap();
        token.map(|token| token.expose().to_owned())
    }

    #[test]
    fn a_saved_token_is_read_in_a_later_run_and_can_be_deleted() {
        let directory = TestDir::new("round");
        assert_eq!(loaded(&directory.store(None, 1)), None);
        directory.store(None, 1).save(&token()).unwrap();
        assert_eq!(loaded(&directory.store(None, 1)).as_deref(), Some(TOKEN));

        directory.store(None, 1).delete().unwrap();
        assert_eq!(loaded(&directory.store(None, 1)), None);
    }

    #[test]
    fn the_file_does_not_show_the_token_and_differs_at_each_save() {
        let directory = TestDir::new("hidden");
        let store = directory.store(None, 1);
        let written = || {
            store.save(&token()).unwrap();
            fs::read(directory.file(FILE_NAME)).unwrap()
        };
        let (first, second) = (written(), written());
        let shows = |bytes: &[u8]| {
            bytes
                .windows(8)
                .any(|part| TOKEN.as_bytes().windows(8).any(|text| text == part))
        };
        assert!(!shows(&first) && !shows(&second));
        assert_ne!(first[4..16], second[4..16], "the nonce");
        assert_eq!(first.len(), 4 + NONCE_LEN + TOKEN.len() + 16);
    }

    #[test]
    fn another_secret_or_the_file_of_another_account_gives_no_token() {
        let directory = TestDir::new("other");
        directory.store(None, 1).save(&token()).unwrap();
        assert_eq!(loaded(&directory.store(None, 2)), None);

        let other = directory.file(&format!("{FILE_NAME}-abc"));
        fs::copy(directory.file(FILE_NAME), &other).unwrap();
        assert_eq!(loaded(&directory.store(Some("abc"), 1)), None);
    }

    #[test]
    fn a_file_that_was_changed_or_cut_gives_no_token() {
        let directory = TestDir::new("changed");
        let store = directory.store(None, 1);
        store.save(&token()).unwrap();
        let path = directory.file(FILE_NAME);
        let whole = fs::read(&path).unwrap();
        for at in 0..whole.len() {
            let mut changed = whole.clone();
            changed[at] ^= 1;
            fs::write(&path, changed).unwrap();
            assert_eq!(loaded(&store), None, "byte {at}");
            fs::write(&path, &whole[..at]).unwrap();
            assert_eq!(loaded(&store), None, "cut at {at}");
        }
        fs::write(&path, &whole).unwrap();
        assert_eq!(loaded(&store).as_deref(), Some(TOKEN));
    }
}
