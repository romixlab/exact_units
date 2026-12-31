//! The flash a printed quantity takes: builds `tools/format_size`'s two images, which print one type of quantity and
//! eight, for `thumbv6m-none-eabi` (Cortex-M0+) and `thumbv7em-none-eabihf` (Cortex-M4F), at `opt-level = "s"` (the
//! profile `release`) and at `opt-level = 3` (the profile `speed`), both with LTO. Fails when the first type (the whole
//! image that prints it, `core::fmt` included) or each further one takes more than its [Limit]. `just format-size`
//! runs it alone; `just test`, and so CI's `test` job, runs it with the rest. Skipped, with a note, where a target
//! isn't installed (`rustup target add ..`); CI's `test` job installs both.
//!
//! The limits are about 3 % above the sizes of 0.3.1 with rustc 1.100, in bytes:
//!
//! | Target, `opt-level` | First type | Limit | Each further type | Limit |
//! |---|---|---|---|---|
//! | `thumbv6m-none-eabi`, `s` | 68549 | 70700 | 443 | 460 |
//! | `thumbv7em-none-eabihf`, `s` | 65033 | 67000 | 452 | 470 |
//! | `thumbv6m-none-eabi`, 3 | 85769 | 88400 | 2539 | 2620 |
//! | `thumbv7em-none-eabihf`, 3 | 85269 | 87900 | 2545 | 2630 |
//!
//! They are raised on purpose, in the change that adds the bytes, never to get a run green. The printing code belongs
//! in functions that aren't generic over the quantity: 0.3.0 had a copy of it in each type,
//! about 15 KB at `opt-level = 3`.

#![expect(
    clippy::print_stdout,
    reason = "the sizes are what a reader of the run looks for"
)]

mod flash_size;
mod plain_cargo;

use flash_size::{build, flash, read};

/// The most flash printed quantities may take on a target, in bytes.
struct Limit {
    target: &'static str,
    /// The image that prints one type.
    first: usize,
    /// What each of seven more types adds to it, on average: its own unit's definition, 400 B, is the most of it.
    further: usize,
}

/// The limits at `opt-level = "s"`.
const SIZE: [Limit; 2] = [
    Limit {
        target: "thumbv6m-none-eabi",
        first: 59_500,
        further: 830,
    },
    Limit {
        target: "thumbv7em-none-eabihf",
        first: 55_900,
        further: 840,
    },
];

/// The limits at `opt-level = 3`, where a copy in each type costs the most.
const SPEED: [Limit; 2] = [
    Limit {
        target: "thumbv6m-none-eabi",
        first: 88_400,
        further: 1_390,
    },
    Limit {
        target: "thumbv7em-none-eabihf",
        first: 87_900,
        further: 1_400,
    },
];

/// Builds the images at `profile` and checks each target's sizes; names every size over its limit.
fn check(profile: &str, limits: &[Limit]) {
    let mut over = Vec::new();
    for limit in limits {
        let target = limit.target;
        let Some(dir) = build("format_size", profile, target) else {
            continue;
        };
        let size = |bin: &str| flash(&read(&dir, bin));
        let (one, eight) = (size("one"), size("eight"));
        let more = eight
            .checked_sub(one)
            .expect("eight types take more than one");
        for (what, bytes, most) in [
            ("the first printed type", one, limit.first),
            ("each further printed type", more.div_ceil(7), limit.further),
        ] {
            println!("{what} on {target} at {profile}: {bytes} B, limit {most} B");
            if let Some(excess @ 1..) = bytes.checked_sub(most) {
                over.push(format!(
                    "{what} on {target} at {profile}: {bytes} B of flash, {excess} B over the limit of {most} B"
                ));
            }
        }
    }
    assert!(
        over.is_empty(),
        "printed quantities outgrew their flash limits (tests/format_size.rs):\n{}",
        over.join("\n")
    );
}

#[test]
fn printed_quantities_stay_in_their_flash_at_opt_level_s() {
    check("release", &SIZE);
}

#[test]
fn printed_quantities_stay_in_their_flash_at_opt_level_3() {
    check("speed", &SPEED);
}
