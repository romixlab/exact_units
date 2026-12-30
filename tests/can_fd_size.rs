//! A CAN FD length and its DLC through `OneOf<CanFdLengths>` and `Coded<CanFdDlc>` cost no more flash on a
//! Cortex-M4F than the same written by hand on a `u8` and a table of 16 (AGENTS.md rule 6: the safe path adds no
//! work): builds `tools/can_fd_size`'s two images, `typed` and `hand`, for `thumbv7em-none-eabihf` at a firmware's
//! release profile (`opt-level = "s"`, LTO) and compares the bytes they put in flash, every allocated section that
//! has contents (`.text`, `.rodata`, `.ARM.exidx`, ..). Skipped, with a note, where the target isn't installed
//! (`rustup target add thumbv7em-none-eabihf`); CI's `test` job installs it.
#![cfg(all(feature = "information", feature = "std"))]
#![expect(
    clippy::print_stdout,
    reason = "the sizes are what a reader of the run looks for"
)]

mod flash_size;
mod plain_cargo;

use flash_size::{build, flash, read};

/// The target, a Cortex-M4F as the CAN FD firmware that uses these types runs on.
const TARGET: &str = "thumbv7em-none-eabihf";

#[test]
fn the_typed_can_fd_length_and_dlc_cost_what_hand_written_ones_do() {
    let Some(dir) = build("can_fd_size", "release", TARGET) else {
        return;
    };
    let size = |bin: &str| flash(&read(&dir, bin));
    let (typed, hand) = (size("typed"), size("hand"));
    println!("flash on {TARGET}: typed {typed} B, hand-written {hand} B");
    assert!(
        typed <= hand,
        "OneOf<CanFdLengths> and Coded<CanFdDlc> take {typed} B of flash, the hand-written code {hand} B"
    );
}
