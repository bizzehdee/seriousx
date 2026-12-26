//! Entries of the applications menu, as the Desktop Entry Specification
//! 1.5 has them.

use std::{
    fs,
    io::{self, Read},
    path::Path,
};

use crate::{Game, ShortcutError};

pub(crate) const ICON_TYPE: &str = "png";
/// What the names of our files start with: the client's own ID, then the
/// game.
const FILE_START: &str = "com.bizzeh.seriousx.game-";
/// The key that says that an entry is ours, and for which game.
const OWNER_KEY: &str = "X-SeriousX-Game=";
/// The most of a file that is read to find its owner.
const MAX_ENTRY: u64 = 16 * 1024;

pub(crate) fn file_name(id: &str, _name: &str) -> String {
    format!("{FILE_START}{id}.desktop")
}

pub(crate) fn icon_file(png: &[u8]) -> Vec<u8> {
    png.to_vec()
}

/// The game that the entry at `path` is ours for.
pub(crate) fn owner(path: &Path) -> Option<String> {
    let mut text = String::new();
    let file = fs::File::open(path).ok()?;
    file.take(MAX_ENTRY).read_to_string(&mut text).ok()?;
    let id = text.lines().find_map(|line| line.strip_prefix(OWNER_KEY))?;
    Some(id.to_owned())
}

pub(crate) fn write(
    path: &Path,
    game: &Game<'_>,
    program: &Path,
    icon: Option<&Path>,
) -> Result<(), ShortcutError> {
    let text = entry(game, program, icon).ok_or(ShortcutError::Program)?;
    // Beside it and then over it, so that the menu never reads half of one.
    let new = path.with_extension("desktop.new");
    let written = fs::write(&new, text).and_then(|()| fs::rename(&new, path));
    if written.is_err() {
        let _: io::Result<()> = fs::remove_file(&new);
    }
    Ok(written?)
}

/// The text of the entry; none for a program that no entry can start.
fn entry(game: &Game<'_>, program: &Path, icon: Option<&Path>) -> Option<String> {
    let mut command = quoted(program)?;
    for argument in game.arguments {
        command.push(' ');
        command.push_str(argument);
    }
    let mut text = format!(
        "[Desktop Entry]\nType=Application\nName={}\nExec={}\nTerminal=false\nCategories=Game;\n",
        value(&label(game.name)),
        value(&command),
    );
    if let Some(icon) = icon.and_then(Path::to_str).filter(|path| is_plain(path)) {
        text.push_str(&format!("Icon={}\n", value(icon)));
    }
    text.push_str(&format!("{OWNER_KEY}{}\n", game.id));
    Some(text)
}

/// `program` as the first word of a command.
fn quoted(program: &Path) -> Option<String> {
    let path = program.to_str()?;
    // The specification takes no `=` there.
    if !program.is_absolute() || !is_plain(path) || path.contains('=') {
        return None;
    }
    let mut quoted = String::from("\"");
    for letter in path.chars() {
        match letter {
            '"' | '`' | '$' | '\\' => quoted.extend(['\\', letter]),
            // A field code otherwise.
            '%' => quoted.push_str("%%"),
            _ => quoted.push(letter),
        }
    }
    quoted.push('"');
    Some(quoted)
}

/// `text` as the value of a key.
fn value(text: &str) -> String {
    text.replace('\\', "\\\\")
}

/// `name` on one line, without control characters.
fn label(name: &str) -> String {
    let name: String = name
        .chars()
        .map(|letter| if letter.is_control() { ' ' } else { letter })
        .collect();
    match name.trim() {
        "" => "SeriousX".to_owned(),
        name => name.to_owned(),
    }
}

fn is_plain(text: &str) -> bool {
    !text.chars().any(char::is_control)
}

#[cfg(test)]
mod tests {
    use std::{path::PathBuf, process::Command};

    use super::*;
    use crate::Shortcuts;

    const GAME: Game<'_> = Game {
        id: "AAA1",
        name: "Contoso Racing",
        arguments: &["play", "--console", "F400", "--game", "AAA1"],
        icon: Some(b"png"),
    };

    /// A folder that goes when the test ends.
    struct NewFolder(PathBuf);

    impl NewFolder {
        fn new(name: &str) -> Self {
            let name = format!("seriousx-shortcuts-{}-{name}", std::process::id());
            let folder = std::env::temp_dir().join(name);
            fs::create_dir_all(&folder).unwrap();
            Self(folder)
        }
    }

    impl Drop for NewFolder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn an_entry_starts_the_program_with_the_game() {
        let text = entry(
            &GAME,
            Path::new("/usr/bin/seriousx"),
            Some(Path::new("/i.png")),
        );
        assert_eq!(
            text.unwrap(),
            "[Desktop Entry]\nType=Application\nName=Contoso Racing\n\
             Exec=\"/usr/bin/seriousx\" play --console F400 --game AAA1\n\
             Terminal=false\nCategories=Game;\nIcon=/i.png\nX-SeriousX-Game=AAA1\n"
        );
    }

    #[test]
    fn a_name_cannot_add_a_line_and_is_never_empty() {
        for (name, line) in [
            ("One\nExec=evil", "Name=One Exec=evil"),
            ("Back\\slash %f", "Name=Back\\\\slash %f"),
            (" \r\n", "Name=SeriousX"),
        ] {
            let game = Game { name, ..GAME };
            let text = entry(&game, Path::new("/usr/bin/seriousx"), None).unwrap();
            assert!(text.lines().any(|one| one == line), "{text}");
            let commands = text.lines().filter(|line| line.starts_with("Exec="));
            assert_eq!(commands.count(), 1);
        }
    }

    #[test]
    fn a_path_is_quoted_and_one_that_cannot_be_is_refused() {
        for (path, wanted) in [
            ("/opt/My Games/sx", Some("\"/opt/My Games/sx\"")),
            ("/a\"b`c$d", Some("\"/a\\\"b\\`c\\$d\"")),
            ("/50%/sx", Some("\"/50%%/sx\"")),
            ("/a\\b", Some("\"/a\\\\b\"")),
            ("/a=b", None),
            ("/a\nb", None),
            ("sx", None),
        ] {
            assert_eq!(quoted(Path::new(path)).as_deref(), wanted, "{path}");
        }
    }

    #[test]
    fn a_shortcut_is_made_found_made_again_and_removed() {
        let folder = NewFolder::new("round");
        let shortcuts = Shortcuts::in_menu_of(&folder.0);
        let program = Path::new("/usr/bin/seriousx");
        assert!(!shortcuts.exists("AAA1", GAME.name));
        shortcuts.remove("AAA1", GAME.name).unwrap();
        for _ in 0..2 {
            shortcuts.create(&GAME, program).unwrap();
            assert!(shortcuts.exists("AAA1", GAME.name));
        }
        assert!(!shortcuts.exists("BBB2", GAME.name));
        let icon = folder.0.join("seriousx/shortcut-icons/AAA1.png");
        assert_eq!(fs::read(&icon).unwrap(), b"png");
        let files = fs::read_dir(folder.0.join("applications")).unwrap();
        assert_eq!(files.count(), 1, "nothing is left beside it");

        shortcuts.remove("AAA1", GAME.name).unwrap();
        assert!(!shortcuts.exists("AAA1", GAME.name));
        assert!(!icon.exists());
    }

    #[test]
    fn a_file_of_another_and_an_odd_argument_are_refused() {
        let folder = NewFolder::new("foreign");
        let shortcuts = Shortcuts::in_menu_of(&folder.0);
        let program = Path::new("/usr/bin/seriousx");
        let path = shortcuts.path("AAA1", GAME.name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "[Desktop Entry]\n").unwrap();
        for refused in [
            shortcuts.create(&GAME, program),
            shortcuts.remove("AAA1", GAME.name),
        ] {
            assert!(matches!(refused, Err(ShortcutError::NotOurs)));
        }
        assert_eq!(fs::read_to_string(&path).unwrap(), "[Desktop Entry]\n");

        for odd in ["../x", "", "a b", "a;b", "$(x)"] {
            let id = Game { id: odd, ..GAME };
            let argument = Game {
                id: "BBB2",
                arguments: &[odd],
                ..GAME
            };
            for game in [id, argument] {
                let refused = shortcuts.create(&game, program);
                assert!(matches!(refused, Err(ShortcutError::Argument)), "{odd}");
            }
        }
    }

    /// The freedesktop.org tool's own opinion, where it is installed.
    #[test]
    fn the_systems_validator_takes_an_entry() {
        let folder = NewFolder::new("valid");
        let shortcuts = Shortcuts::in_menu_of(&folder.0);
        let game = Game {
            name: "Quiet \\ Harbour: 100%",
            ..GAME
        };
        shortcuts
            .create(&game, Path::new("/opt/My $Games/50%/sx"))
            .unwrap();
        let path = shortcuts.path("AAA1", game.name);
        match Command::new("desktop-file-validate").arg(&path).output() {
            Ok(output) => {
                let said = String::from_utf8_lossy(&output.stdout).into_owned();
                assert!(output.status.success(), "{said}");
            }
            Err(error) => assert_eq!(error.kind(), io::ErrorKind::NotFound),
        }
    }
}
