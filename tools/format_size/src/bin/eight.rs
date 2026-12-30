//! Eight types of quantity printed: the millivolts of `one`, and seven more that differ in unit, prefix or storage.
#![no_std]
#![no_main]

use exact_units::Fixed;
use exact_units::prefix::{Kilo, Micro, Milli, One};
use exact_units::units::{Ampere, Hertz, Kelvin, Ohm, Second, Volt, Watt};
use format_size::print;

/// Prints them.
#[unsafe(no_mangle)]
pub extern "C" fn _start() -> ! {
    print(&[
        &Fixed::<Volt, Milli, i32>::new(3300),
        &Fixed::<Volt, Micro, i32>::new(-125),
        &Fixed::<Ampere, Milli, i16>::new(750),
        &Fixed::<Ohm, One, u32>::new(4700),
        &Fixed::<Watt, Milli, u16>::new(2475),
        &Fixed::<Second, Micro, u64>::new(1_000_000),
        &Fixed::<Hertz, Kilo, u8>::new(48),
        &Fixed::<Kelvin, Milli, i64>::new(298_150),
    ]);
    loop {
        core::hint::spin_loop();
    }
}
