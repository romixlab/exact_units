//! `cargo` for a test that builds a firmware image or its asm.

use std::process::Command;

/// `cargo` without the flags of the outer build: coverage's instrument the code and need a `profiler_builtins`
/// that a firmware target doesn't have.
pub(crate) fn plain_cargo() -> Command {
    let mut cargo = Command::new(env!("CARGO"));
    for var in [
        "RUSTFLAGS",
        "CARGO_ENCODED_RUSTFLAGS",
        "RUSTC_WRAPPER",
        "RUSTC_WORKSPACE_WRAPPER",
    ] {
        cargo.env_remove(var);
    }
    cargo
}
