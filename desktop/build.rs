//! Windows: puts packaging/icon.ico into the program file, as icon number 1. That is the icon
//! File Explorer and the taskbar show. The linker takes a compiled resource file directly,
//! so this writes one instead of needing the Windows SDK's resource compiler.

use std::{env, fs, path::PathBuf};

const ICON: u16 = 3;
const ICON_GROUP: u16 = 14;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=packaging/icon.ico");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let ico = fs::read("packaging/icon.ico").expect("packaging/icon.ico");
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR")).join("icon.res");
    fs::write(&out, resources(&ico)).expect("write icon.res");
    println!("cargo:rustc-link-arg-bins={}", out.display());
}

/// An .ico file is a list of pictures with their offsets. In a program file, each picture is
/// a resource of its own and the list names them by number.
fn resources(ico: &[u8]) -> Vec<u8> {
    let u16_at = |at: usize| u16::from_le_bytes([ico[at], ico[at + 1]]);
    let u32_at = |at: usize| u32::from_le_bytes([ico[at], ico[at + 1], ico[at + 2], ico[at + 3]]) as usize;
    let mut res = Vec::new();
    add(&mut res, 0, 0, 0, &[]); // the empty entry every .res file starts with
    let mut group = ico[..6].to_vec();
    for i in 0..u16_at(4) {
        let entry = 6 + 16 * usize::from(i);
        let (len, at) = (u32_at(entry + 8), u32_at(entry + 12));
        add(&mut res, ICON, i + 1, 0x1010, &ico[at..at + len]);
        group.extend_from_slice(&ico[entry..entry + 12]);
        group.extend_from_slice(&(i + 1).to_le_bytes());
    }
    add(&mut res, ICON_GROUP, 1, 0x1030, &group);
    res
}

fn add(res: &mut Vec<u8>, kind: u16, name: u16, flags: u16, data: &[u8]) {
    const HEADER: u32 = 32;
    const US_ENGLISH: u16 = 0x0409;
    res.extend_from_slice(&(data.len() as u32).to_le_bytes());
    res.extend_from_slice(&HEADER.to_le_bytes());
    for id in [kind, name] {
        res.extend_from_slice(&0xffff_u16.to_le_bytes()); // "a number follows, not text"
        res.extend_from_slice(&id.to_le_bytes());
    }
    res.extend_from_slice(&0_u32.to_le_bytes()); // data version
    res.extend_from_slice(&flags.to_le_bytes());
    res.extend_from_slice(&if kind == 0 { 0 } else { US_ENGLISH }.to_le_bytes());
    res.extend_from_slice(&[0; 8]); // version, characteristics
    res.extend_from_slice(data);
    res.resize(res.len().next_multiple_of(4), 0);
}
