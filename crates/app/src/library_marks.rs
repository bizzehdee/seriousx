//! The user's own marks on the library's games: the favourites, which come
//! first, and the hidden ones (#256). They are kept in a file of their own
//! in the client's state folder, as nothing can give them back.

use std::{
    collections::BTreeSet,
    io,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};
use seriousx_signalling::is_product_id;

use crate::state_file;

/// The file's name, in the client's state folder.
const FILE_NAME: &str = "library-marks.json";

/// The marks of one game.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Marked {
    pub(crate) favourite: bool,
    pub(crate) hidden: bool,
}

/// The games marked, by product ID in capitals: a game has the same one on
/// the console and in the cloud.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Marks {
    favourites: BTreeSet<String>,
    hidden: BTreeSet<String>,
}

impl Marks {
    /// The marks kept in `folder`; none when the file cannot be read.
    pub(crate) fn load(folder: &Path) -> Self {
        let mut marks: Self = state_file::load(&file(folder));
        marks.favourites.retain(|id| is_product_id(id));
        marks.hidden.retain(|id| is_product_id(id));
        marks
    }

    /// Keeps the marks in `folder`. A failure is only logged.
    pub(crate) fn save(&self, folder: &Path) {
        if let Err(error) = state_file::save(&file(folder), self) {
            tracing::warn!(kind = ?error.kind(), "the marks on the games could not be kept");
        }
    }

    /// Deletes the marks kept in `folder`.
    pub(crate) fn delete(folder: &Path) -> io::Result<()> {
        state_file::delete(&file(folder))
    }

    /// The marks of the game `product_id`.
    pub(crate) fn of(&self, product_id: &str) -> Marked {
        let id = product_id.to_ascii_uppercase();
        Marked {
            favourite: self.favourites.contains(&id),
            hidden: self.hidden.contains(&id),
        }
    }

    /// Gives the game `product_id` the marks `marked`.
    pub(crate) fn set(&mut self, product_id: &str, marked: Marked) {
        for (marks, on) in [
            (&mut self.favourites, marked.favourite),
            (&mut self.hidden, marked.hidden),
        ] {
            let id = product_id.to_ascii_uppercase();
            if on {
                marks.insert(id);
            } else {
                marks.remove(&id);
            }
        }
    }

    pub(crate) fn any_hidden(&self) -> bool {
        !self.hidden.is_empty()
    }
}

fn file(folder: &Path) -> PathBuf {
    folder.join(FILE_NAME)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::state_file::tests::NewFolder;

    const FAVOURITE: Marked = Marked {
        favourite: true,
        hidden: false,
    };
    const HIDDEN: Marked = Marked {
        favourite: false,
        hidden: true,
    };

    #[test]
    fn the_marks_are_kept_whatever_the_case_of_the_id() {
        let folder = NewFolder::new("marks");
        let mut marks = Marks::load(&folder.0);
        assert_eq!(marks, Marks::default());
        marks.set("aaa1", FAVOURITE);
        marks.set("BBB2", HIDDEN);
        marks.save(&folder.0);

        let mut marks = Marks::load(&folder.0);
        assert_eq!(marks.of("AAA1"), FAVOURITE);
        assert_eq!(marks.of("bbb2"), HIDDEN);
        assert_eq!(marks.of("CCC3"), Marked::default());
        marks.set("BBB2", Marked::default());
        assert!(!marks.any_hidden());

        Marks::delete(&folder.0).unwrap();
        Marks::delete(&folder.0).unwrap();
        assert_eq!(Marks::load(&folder.0), Marks::default());
    }

    #[test]
    fn a_broken_file_and_an_odd_id_mark_nothing() {
        let folder = NewFolder::new("marks-broken");
        fs::create_dir_all(&folder.0).unwrap();
        fs::write(file(&folder.0), "{ not json").unwrap();
        assert_eq!(Marks::load(&folder.0), Marks::default());

        let odd = r#"{ "favourites": ["../x", "AAA1"] }"#;
        fs::write(file(&folder.0), odd).unwrap();
        let marks = Marks::load(&folder.0);
        assert_eq!(marks.favourites, ["AAA1".to_owned()].into());
    }
}
