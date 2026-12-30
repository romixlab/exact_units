//! The integer scaling path across run-time prefixes (`Prefix::ratio_to`, `PrefixRatio::requantize` on `u32`, a power
//! of 2's ratio from `Prefix::from_pow2`) in the shape ww_si's `<u32 as ToIn>::of_value` and `scale_pow2` call it,
//! beside a `Fixed` conversion between two compile-time prefixes on `u32`: builds `tools/prefix_size`'s image for
//! `thumbv7em-none-eabihf` at a firmware's release profile (`opt-level = "s"`, LTO) and checks the bytes it puts in
//! flash, every allocated section that has contents. They stay at most what exact_units e362e57 took (7252 B), so a
//! change that copies `ratio_to`'s fast path back into each caller fails here, not in a firmware later. Skipped, with
//! a note, where the target isn't installed (`rustup target add thumbv7em-none-eabihf`); CI's `test` job installs it.
#![expect(
    clippy::print_stdout,
    reason = "the size is what a reader of the run looks for"
)]

mod flash_size;
mod plain_cargo;

use flash_size::{build, flash, read};

/// The target, a Cortex-M4F as the firmware that converts across prefixes with ww_si runs on.
const TARGET: &str = "thumbv7em-none-eabihf";

/// The flash the image took with exact_units at e362e57, before `ratio_to`'s fast path was a table: the most it may
/// take. The fix took it to 6726 B (rustc 1.99).
const MAX_FLASH: usize = 7252;

#[test]
fn scaling_across_run_time_prefixes_takes_no_more_flash_than_at_e362e57() {
    let Some(dir) = build("prefix_size", "release", TARGET) else {
        return;
    };
    let size = flash(&read(&dir, "prefix"));
    println!("flash on {TARGET}: {size} B, at most {MAX_FLASH} B");
    assert!(
        size <= MAX_FLASH,
        "the integer scaling path takes {size} B of flash, {MAX_FLASH} B at exact_units e362e57"
    );
}
