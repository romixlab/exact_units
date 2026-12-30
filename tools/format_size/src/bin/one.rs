//! One type of quantity printed: millivolts.
#![no_std]
#![no_main]

use exact_units::Fixed;
use exact_units::prefix::Milli;
use exact_units::units::Volt;
use format_size::print;

/// Prints it.
#[unsafe(no_mangle)]
pub extern "C" fn _start() -> ! {
    print(&[&Fixed::<Volt, Milli, i32>::new(3300)]);
    loop {
        core::hint::spin_loop();
    }
}
