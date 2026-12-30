//! A count at a time base read at run time ([Ticks](exact_units::Ticks), `u32` and `u64`) into 90 kHz ticks by a
//! named rounding, beside the same conversion between two compile-time scales (`Fixed`): builds `tools/scaled_size`'s
//! three images for `thumbv7em-none-eabihf` (Cortex-M4F) and `thumbv6m-none-eabi` (Cortex-M0+) at a firmware's
//! release profile (`opt-level = "s"`, LTO) and checks what they link. The run-time scale costs at most 6 KiB of
//! flash on either core (the compile-time one folds to a few instructions), and links no float routine and no 128-bit
//! arithmetic: the kernel's 32-bit limbs and the core's own `u64` division. `docs/maths/run_time_scales.md` quotes
//! the numbers this prints. Skipped, with a note, where a target isn't installed (`rustup target add ..`); CI's
//! `test` job installs both.

#![expect(
    clippy::arithmetic_side_effects,
    reason = "offsets within an ELF image of a few kB, which fit"
)]
#![expect(
    clippy::print_stdout,
    reason = "the sizes are what a reader of the run looks for"
)]

mod flash_size;
mod plain_cargo;

use flash_size::{build, flash, le, read, sections};

/// A Cortex-M4F and a Cortex-M0+, which has no divide instruction.
const TARGETS: [&str; 2] = ["thumbv7em-none-eabihf", "thumbv6m-none-eabi"];

/// The most flash a run-time conversion may take, either storage, either core.
const MAX_RUNTIME: usize = 6 * 1024;

/// Routines a run-time conversion must not link: soft floats and 128-bit arithmetic.
const FORBIDDEN: [&str; 9] = [
    "__aeabi_d",
    "__aeabi_f",
    "__aeabi_i2d",
    "__aeabi_ul2d",
    "__udivti3",
    "__umodti3",
    "__multi3",
    "u128_div_rem",
    "libm",
];

/// The names in the image's symbol table (`SHT_SYMTAB`, its strings in the section it links to).
fn symbols(elf: &[u8]) -> Vec<String> {
    let headers: Vec<usize> = sections(elf).collect();
    let symtab = *headers
        .iter()
        .find(|&&h| le(elf, h + 4, 4) == 2)
        .expect("a symbol table");
    let strtab = headers[le(elf, symtab + 24, 4)];
    let (off, size) = (le(elf, symtab + 16, 4), le(elf, symtab + 20, 4));
    let strings = le(elf, strtab + 16, 4);
    (off..off + size)
        .step_by(16)
        .map(|entry| {
            let start = strings + le(elf, entry, 4);
            let end = elf[start..]
                .iter()
                .position(|&b| b == 0)
                .map_or(start, |n| start + n);
            String::from_utf8_lossy(&elf[start..end]).into_owned()
        })
        .collect()
}

#[test]
fn a_run_time_scale_costs_at_most_6_kib_and_links_no_float_or_128_bit_code() {
    for target in TARGETS {
        let Some(dir) = build("scaled_size", "release", target) else {
            continue;
        };
        let fixed = flash(&read(&dir, "fixed"));
        let mut sizes = Vec::new();
        for bin in ["ticks_u32", "ticks_u64"] {
            let elf = read(&dir, bin);
            let size = flash(&elf);
            sizes.push(format!("{bin} {size} B"));
            assert!(
                size <= MAX_RUNTIME,
                "{bin} takes {size} B of flash on {target}"
            );
            for name in symbols(&elf) {
                assert!(
                    !FORBIDDEN.iter().any(|f| name.contains(f)),
                    "{bin} links {name} on {target}"
                );
            }
        }
        println!("flash on {target}: Fixed {fixed} B, {}", sizes.join(", "));
    }
}
