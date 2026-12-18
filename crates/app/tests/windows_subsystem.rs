//! `seriousx.exe` is a GUI program, so that Windows opens no terminal when
//! it is started from the Start menu or Explorer (#204).

#![cfg(windows)]

use std::fs;

/// Where the PE format keeps the offset of the PE signature.
const PE_OFFSET_AT: usize = 0x3c;
const PE_SIGNATURE: &[u8] = b"PE\0\0";
/// The COFF file header that follows the signature.
const COFF_HEADER_LEN: usize = 20;
/// The subsystem's offset in the optional header, the same in PE32 and PE32+.
const SUBSYSTEM_IN_OPTIONAL_HEADER: usize = 68;
const IMAGE_SUBSYSTEM_WINDOWS_GUI: u16 = 2;

fn subsystem(image: &[u8]) -> u16 {
    let pe = u32::from_le_bytes(image[PE_OFFSET_AT..PE_OFFSET_AT + 4].try_into().unwrap()) as usize;
    assert_eq!(
        &image[pe..pe + PE_SIGNATURE.len()],
        PE_SIGNATURE,
        "not a PE image"
    );
    let at = pe + PE_SIGNATURE.len() + COFF_HEADER_LEN + SUBSYSTEM_IN_OPTIONAL_HEADER;
    u16::from_le_bytes(image[at..at + 2].try_into().unwrap())
}

#[test]
fn the_binary_is_a_gui_program() {
    let image = fs::read(env!("CARGO_BIN_EXE_seriousx")).unwrap();

    assert_eq!(subsystem(&image), IMAGE_SUBSYSTEM_WINDOWS_GUI);
}
