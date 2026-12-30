//! The flash a firmware image takes, for a test that builds one of `tools/` and limits its size.
#![expect(
    clippy::arithmetic_side_effects,
    reason = "offsets within an ELF image of some tens of kB, which fit"
)]

use std::path::{Path, PathBuf};

use crate::plain_cargo::plain_cargo;

/// Builds the images of `tools/TOOL` at `profile` for `target` into `target/TOOL` and gives their directory,
/// `None` (with a note) where the target isn't installed.
#[expect(
    clippy::print_stdout,
    reason = "the note when the target isn't installed is what a reader of the run looks for"
)]
pub(crate) fn build(tool: &str, profile: &str, target: &str) -> Option<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let target_dir = root.join("target").join(tool);
    let out = plain_cargo()
        .args(["build", "--profile", profile, "--target", target])
        .arg("--manifest-path")
        .arg(root.join("tools").join(tool).join("Cargo.toml"))
        .arg("--target-dir")
        .arg(&target_dir)
        .output()
        .expect("cargo build runs");
    let stderr = String::from_utf8_lossy(&out.stderr);
    if !out.status.success() && stderr.contains("may not be installed") {
        println!("skipped: {target} isn't installed (rustup target add {target})");
        return None;
    }
    assert!(
        out.status.success(),
        "tools/{tool} didn't build for {target}:\n{stderr}"
    );
    Some(target_dir.join(target).join(profile))
}

/// The bytes of the image `bin` in `dir`, the directory [build] gave.
pub(crate) fn read(dir: &Path, bin: &str) -> Vec<u8> {
    let path = dir.join(bin);
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// A little-endian `u16` or `u32` of `elf` at `at`.
pub(crate) fn le(elf: &[u8], at: usize, len: usize) -> usize {
    let bytes = elf
        .get(at..at.saturating_add(len))
        .unwrap_or_else(|| panic!("the ELF ends before byte {at}"));
    bytes
        .iter()
        .rev()
        .fold(0, |n, &b| (n << 8) | usize::from(b))
}

/// The section headers of an ELF32 image: their offsets in the file.
pub(crate) fn sections(elf: &[u8]) -> impl Iterator<Item = usize> + '_ {
    assert_eq!(
        elf.get(..5),
        Some(&b"\x7fELF\x01"[..]),
        "not an ELF32 image"
    );
    let (shoff, shentsize, shnum) = (le(elf, 0x20, 4), le(elf, 0x2E, 2), le(elf, 0x30, 2));
    (0..shnum).map(move |i| shoff + i * shentsize)
}

/// The bytes an image puts in flash: the sizes of its sections that are allocated (`SHF_ALLOC`) and have contents in
/// the file (not `SHT_NOBITS`, `.bss`).
pub(crate) fn flash(elf: &[u8]) -> usize {
    sections(elf)
        .filter(|&h| le(elf, h + 8, 4) & 0x2 != 0 && le(elf, h + 4, 4) != 8)
        .map(|h| le(elf, h + 20, 4))
        .sum()
}
