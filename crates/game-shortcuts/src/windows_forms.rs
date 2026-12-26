//! The forms that Windows wants of a shortcut's name and icon.

/// The longest file name, in characters, without its type.
const MAX_NAME: usize = 80;
/// The names that Windows keeps for devices.
const DEVICES: [&str; 6] = ["CON", "PRN", "AUX", "NUL", "COM", "LPT"];

/// The file name of the shortcut of a game named `name`.
pub(crate) fn link_name(name: &str) -> String {
    let name: String = name
        .chars()
        .map(|letter| match letter {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => ' ',
            letter if letter.is_control() => ' ',
            letter => letter,
        })
        .take(MAX_NAME)
        .collect();
    let words: Vec<&str> = name.split_whitespace().collect();
    let name = words.join(" ");
    let name = name.trim_matches(['.', ' ']);
    let first = name.split('.').next().unwrap_or_default().trim_end();
    let stem = first.trim_end_matches(|letter: char| letter.is_ascii_digit());
    let device = DEVICES.iter().any(|one| one.eq_ignore_ascii_case(stem));
    if name.is_empty() || device {
        format!("SeriousX {name}").trim_end().to_owned() + ".lnk"
    } else {
        format!("{name}.lnk")
    }
}

/// `png` as an icon file with that one picture, which Windows takes as a
/// PNG since Vista.
pub(crate) fn icon(png: &[u8]) -> Vec<u8> {
    const HEADER: u32 = 6 + 16;
    let mut file = Vec::with_capacity(png.len() + HEADER as usize);
    // Reserved, the type "icon", and one picture.
    for word in [0_u16, 1, 1] {
        file.extend(word.to_le_bytes());
    }
    // Width and height, where 0 is 256; no palette; reserved.
    file.extend([0, 0, 0, 0]);
    // Planes and bits for each pixel.
    for word in [1_u16, 32] {
        file.extend(word.to_le_bytes());
    }
    file.extend((png.len() as u32).to_le_bytes());
    file.extend(HEADER.to_le_bytes());
    file.extend(png);
    file
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_name_is_one_that_windows_takes() {
        for (name, file) in [
            ("Contoso Racing", "Contoso Racing.lnk"),
            (
                "Quiet: The \"Best\" / Edition?",
                "Quiet The Best Edition.lnk",
            ),
            ("..\\..\\evil", "evil.lnk"),
            ("Dots...", "Dots.lnk"),
            ("con", "SeriousX con.lnk"),
            ("COM1.old", "SeriousX COM1.old.lnk"),
            ("Control", "Control.lnk"),
            ("???", "SeriousX.lnk"),
        ] {
            assert_eq!(link_name(name), file);
        }
        assert_eq!(link_name(&"é".repeat(500)).chars().count(), MAX_NAME + 4);
    }

    #[test]
    fn an_icon_has_the_picture_after_its_header() {
        let icon = icon(b"\x89PNG....");
        assert_eq!(&icon[..6], [0, 0, 1, 0, 1, 0]);
        assert_eq!(u32::from_le_bytes(icon[14..18].try_into().unwrap()), 8);
        let at = u32::from_le_bytes(icon[18..22].try_into().unwrap()) as usize;
        assert_eq!(&icon[at..], b"\x89PNG....");
    }
}
