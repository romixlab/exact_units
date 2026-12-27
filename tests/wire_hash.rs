//! The wire hash of a quantity (IO-27): one change to its unit, step, storage or bounds is another hash.
#![cfg(all(feature = "shrink_wrap", feature = "std"))]

use exact_units::niche::{Clipped, LowRail, Niched, Null};
use exact_units::origins::{Celsius, Fahrenheit};
use exact_units::prefix::{Centi, Micro, Milli, One, Pow10, Rational};
use exact_units::units::{Ampere, Kelvin, Packet, Per, Sample, Second, Volt};
use exact_units::{
    Complex, Fixed, Index, IndexFrom1, Point, Range, RangeDec, SIExpr, Saturating, Scaled, Seq,
    Unbounded,
};
use shrink_wrap::prelude::*;
use shrink_wrap::wire_hash::WireHash;

fn hash<T: WireHash>() -> u64 {
    T::WIRE_HASH.expect("the type has a hash")
}

type Millivolts = Fixed<Volt, Milli, u16>;

#[test]
fn one_change_to_a_quantity_is_another_hash() {
    let hashes = [
        ("base", hash::<Millivolts>()),
        ("unit", hash::<Fixed<Ampere, Milli, u16>>()),
        (
            "compound unit",
            hash::<Fixed<Per<Volt, Second>, Milli, u16>>(),
        ),
        (
            "compound unit, turned",
            hash::<Fixed<Per<Second, Volt>, Milli, u16>>(),
        ),
        ("step", hash::<Fixed<Volt, Micro, u16>>()),
        (
            "step with a prime",
            hash::<Fixed<Volt, Rational<33, 10>, u16>>(),
        ),
        ("sign", hash::<Fixed<Volt, Milli, i16>>()),
        ("width", hash::<Fixed<Volt, Milli, u32>>()),
        ("bits", hash::<Fixed<Volt, Milli, U12>>()),
        ("bounds", hash::<Fixed<Volt, Milli, u16, Range<0, 100>>>()),
        (
            "other bounds",
            hash::<Fixed<Volt, Milli, u16, Range<0, 200>>>(),
        ),
        ("saturating", hash::<Fixed<Volt, Milli, u16, Saturating>>()),
        ("float", hash::<Fixed<Volt, One, f32>>()),
        (
            "float bounds",
            hash::<Fixed<Volt, One, f32, RangeDec<0, 5, -1>>>(),
        ),
        ("complex", hash::<Complex<Volt, Milli, i16>>()),
        ("scaled", hash::<Scaled<Volt, u16>>()),
        (
            "niche",
            hash::<Niched<Fixed<Volt, Milli, u16, Range<0, 100>>, Null<255>>>(),
        ),
        (
            "other niche",
            hash::<Niched<Fixed<Volt, Milli, u16, Range<0, 100>>, Null<254>>>(),
        ),
        ("clipped", hash::<Clipped<Millivolts>>()),
        ("clipped below", hash::<Clipped<Millivolts, LowRail>>()),
        ("index", hash::<Index<Sample, u16>>()),
        ("index of another", hash::<Index<Packet, u16>>()),
        ("index from 1", hash::<IndexFrom1<Sample, u16>>()),
        ("sequence", hash::<Seq<Sample, u16>>()),
        ("point", hash::<Point<Celsius, Fixed<Kelvin, Centi, i16>>>()),
        (
            "other origin",
            hash::<Point<Fahrenheit, Fixed<Kelvin, Centi, i16>>>(),
        ),
        ("unit at run time", hash::<SIExpr<'static>>()),
    ];
    for (i, (a, hash_a)) in hashes.iter().enumerate() {
        for (b, hash_b) in &hashes[i + 1..] {
            assert_ne!(hash_a, hash_b, "{a} and {b}");
        }
    }
}

#[test]
fn the_same_step_and_bounds_are_one_hash() {
    assert_eq!(
        hash::<Millivolts>(),
        hash::<Fixed<Volt, Pow10<-3>, u16, Unbounded>>()
    );
}

/// A list's item.
#[derive_shrink_wrap(borrowed)]
struct Channel<'i> {
    /// Its name.
    name: &'i str,
    /// Its largest reading.
    full_scale: Millivolts,
}

#[test]
fn a_struct_of_quantities_has_a_hash() {
    assert!(<Channel<'_> as WireHash>::WIRE_HASH.is_some());
}
