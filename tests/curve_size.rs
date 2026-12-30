//! A PQ encode by the float-free certified edge ([encode_certified](exact_units::codec::CurveDef::encode_certified),
//! integer intervals) beside the certified `f64` one ([encode_f64](exact_units::codec::CurveDef::encode_f64), `libm`'s
//! `pow` in software `f64`, the M4F's FPU being single precision): builds `tools/curve_size`'s two images,
//! `certified` and `float`, for `thumbv7em-none-eabihf` at a firmware's release profile (`opt-level = "s"`, LTO) and
//! measures the bytes each puts in flash, every allocated section that has contents. Both carry the exact path and
//! `Fraction`'s arithmetic, most of either image; the float-free edge costs at most 4 KiB beyond the `f64` one, and
//! needs neither `libm` nor an FPU. `docs/fixed_point/video.md` quotes the numbers this prints. Skipped, with a note,
//! where the target isn't installed (`rustup target add thumbv7em-none-eabihf`); CI's `test` job installs it.
#![cfg(all(feature = "libm", feature = "std"))]
#![expect(
    clippy::print_stdout,
    reason = "the sizes are what a reader of the run looks for"
)]

mod flash_size;
mod plain_cargo;

use flash_size::{build, flash, read};

/// The target, a Cortex-M4F: an FPU for `f32` alone, so `f64` runs in software.
const TARGET: &str = "thumbv7em-none-eabihf";

#[test]
fn the_float_free_edge_costs_at_most_4_kib_beyond_the_f64_one() {
    let Some(dir) = build("curve_size", "release", TARGET) else {
        return;
    };
    let size = |bin: &str| flash(&read(&dir, bin));
    let (certified, float) = (size("certified"), size("float"));
    println!("flash on {TARGET}: certified {certified} B, f64 {float} B");
    assert!(
        certified <= float + 4096,
        "the float-free edge takes {certified} B of flash, the f64 one {float} B"
    );
}
