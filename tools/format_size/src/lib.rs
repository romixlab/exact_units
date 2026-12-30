//! What both images share: a sink the text goes to, and the panic handler. The images differ only in how many types of
//! quantity they print.
#![no_std]

use core::fmt::{self, Display, Write};
use core::hint::black_box;

/// Takes the text and keeps none of it: a firmware's UART or log, without its code.
struct Sink;

impl Write for Sink {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        black_box(s);
        Ok(())
    }
}

/// Prints each value with a call the optimiser can't see through, so the whole `Display` of each type is linked.
#[inline(never)]
pub fn print(values: &[&dyn Display]) {
    for value in black_box(values) {
        // the sink never fails, and an image has nobody to tell
        let _ = black_box(write!(Sink, "{value}"));
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo<'_>) -> ! {
    loop {
        core::hint::spin_loop();
    }
}
