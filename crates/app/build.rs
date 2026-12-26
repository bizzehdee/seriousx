//! Makes the code that gives the window's texts from the language files
//! (#243), and embeds the logo in `seriousx.exe` as its icon when the target
//! is Windows with MSVC's linker (B28). Explorer, the Start menu and a pinned
//! taskbar button show a program's first icon resource, and the window loads
//! it too.

use std::{env, ffi::OsStr, fs, path::PathBuf};

#[path = "src/app_icon.rs"]
mod app_icon;
#[path = "build/icon_resource.rs"]
mod icon_resource;
#[path = "build/language_texts.rs"]
mod language_texts;

/// Where the language files are, one for each language.
const LANGUAGES: &str = "data/languages";

/// The sizes Windows asks for: the small and large icons at 100% to 200%
/// scale, and Explorer's largest view.
const ICON_SIZES: [u32; 8] = [16, 20, 24, 32, 40, 48, 64, 256];

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    write_language_texts();
    embed_icon();
}

fn out_dir() -> PathBuf {
    PathBuf::from(env::var_os("OUT_DIR").expect("Cargo sets OUT_DIR"))
}

fn write_language_texts() {
    println!("cargo::rerun-if-changed=build/language_texts.rs");
    println!("cargo::rerun-if-changed={LANGUAGES}");
    let languages = fs::read_dir(LANGUAGES)
        .expect("the folder of the language files can be read")
        .map(|entry| entry.expect("the folder can be listed").path())
        .filter(|path| path.extension() == Some(OsStr::new("json")))
        .map(|path| {
            let tag = path.file_stem().and_then(OsStr::to_str);
            let json = fs::read_to_string(&path).expect("a language file can be read");
            language_texts::Language::read(tag.expect("a tag is text"), &json)
        })
        .collect::<Result<Vec<_>, _>>();
    match languages.and_then(language_texts::code) {
        Ok(code) => fs::write(out_dir().join("language_texts.rs"), code)
            .expect("the texts' code can be written"),
        Err(error) => panic!("{error}"),
    }
}

fn embed_icon() {
    println!("cargo::rerun-if-changed=src/app_icon.rs");
    println!("cargo::rerun-if-changed=build/icon_resource.rs");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    if env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") {
        println!("cargo::warning=the program's icon is embedded only with MSVC's linker");
        return;
    }
    let images: Vec<(u32, Vec<u8>)> = ICON_SIZES
        .iter()
        .map(|&size| (size, app_icon::rgba(size)))
        .collect();
    let resource = icon_resource::resource(app_icon::RESOURCE_ID, &images);
    let path = out_dir().join("seriousx-icon.res");
    fs::write(&path, resource).expect("the icon resource can be written");
    // The linker takes a compiled resource file as an input.
    println!("cargo::rustc-link-arg-bins={}", path.display());
}
