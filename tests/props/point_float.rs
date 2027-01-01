//! A point into or out of a float storage, and any rounded one, against the exact value `(x · step₁ + offset₁ −
//! offset₂) / step₂` as a big rational, reduced into the period of a modulo origin: `to` gives it only where it is a
//! value of the target, `to_rounded` rounds it once, and neither is ever infinite. A turn in radians is checked
//! against 50 digits of π.
#![expect(
    clippy::arithmetic_side_effects,
    reason = "a test computes with the values it chose, which fit; an overflow fails the test"
)]

use crate::float_conv::{Float, repr, round_float, round_int};
use crate::reference::modulo;
use crate::rounding::Int;
use exact_units::prefix::Rational;
use exact_units::units::Ratio;
use exact_units::{Fixed, FixedScale, Modulo, Offset, Origin, Point, Repr, Rounding, Storage};
use num_rational::BigRational;

macro_rules! origins {
    ($($name:ident: $offset:expr $(, $modulus:ty)?;)*) => {$(
        exact_units::origin! {
            /// An origin of the property.
            pub(crate) struct $name { unit: Ratio, symbol: "", offset: $offset $(, modulus: $modulus)? }
        }
    )*};
}

origins! {
    Zero: Offset::ZERO;
    Third: Offset::ratio(5, 3);
    Ice: Offset::decimal(27315, -2);
    Turn: Offset::ZERO, Modulo<Rational<360, 1>>;
    TurnAt: Offset::ratio(1, 2), Modulo<Rational<360, 1>>;
    Odd: Offset::ratio(-11, 4), Modulo<Rational<7, 3>>;
}

fn q(n: i64, d: i64) -> BigRational {
    BigRational::new(n.into(), d.into())
}

/// An origin's offset, its period and a step, as the case states them.
pub(crate) struct Side {
    off: (i64, i64),
    step: (i64, i64),
    period: Option<(i64, i64)>,
}

/// The exact number in the target's steps, before any reduction, and the period in those steps.
fn exact<T: Storage>(x: T, from: &Side, to: &Side) -> (BigRational, Option<BigRational>) {
    let of = |(n, d)| q(n, d);
    let y = (repr(x.to_repr()) * of(from.step) + of(from.off) - of(to.off)) / of(to.step);
    (y, to.period.map(|p| of(p) / of(to.step)))
}

/// `y` less the whole periods in it: in `[0, m)`.
fn wrap(y: &BigRational, m: &BigRational) -> BigRational {
    y - (y / m).floor() * m
}

fn finite<T: Storage>(x: T) -> bool {
    !matches!(x.to_repr(), Repr::Float(f) if !f.is_finite())
}

/// `x` of `O1` in `P1` into the float `F` of `O2` in `P2`.
pub(crate) fn into_float<O1, P1, T, O2, P2, F>(x: T, from: &Side, to: &Side, r: Rounding)
where
    O1: Origin<Unit = Ratio>,
    O2: Origin<Unit = Ratio, Reference = O1::Reference>,
    P1: FixedScale,
    P2: FixedScale,
    T: Storage + core::fmt::Debug,
    F: Float,
{
    if !finite(x) {
        return;
    }
    let p = Point::<O1, Fixed<Ratio, P1, T>>::new(Fixed::try_new(x).expect("finite"));
    let (y, period) = exact(x, from, to);
    let y = match &period {
        Some(m) => wrap(&y, m),
        None => y,
    };
    let (rounded, is) = round_float::<F>(&y, r);
    // up to the period's end is its start
    let rounded = rounded.map(|v| match &period {
        Some(m) if repr(Repr::Float(v)) >= *m => 0.0,
        _ => v,
    });
    let what = format!("{x:?} {r:?}: {y}");
    let got = p.to::<O2, P2, F>().map(|p| p.raw().into());
    assert_eq!(got, rounded.filter(|_| is), "to {what}");
    let got = p.to_rounded::<O2, P2, F>(r).map(|p| p.raw().into());
    assert_eq!(got, rounded, "to_rounded {what}");
}

/// `x` of `O1` in `P1` into the integer `T2` of `O2` in `P2`: a signed one counts from half a period below 0.
pub(crate) fn into_int<O1, P1, T, O2, P2, T2>(x: T, from: &Side, to: &Side, r: Rounding)
where
    O1: Origin<Unit = Ratio>,
    O2: Origin<Unit = Ratio, Reference = O1::Reference>,
    P1: FixedScale,
    P2: FixedScale,
    T: Storage + core::fmt::Debug,
    T2: Int,
{
    if !finite(x) {
        return;
    }
    let p = Point::<O1, Fixed<Ratio, P1, T>>::new(Fixed::try_new(x).expect("finite"));
    let (y, period) = exact(x, from, to);
    let signed = T2::MIN_INT < 0;
    let (y, m) = match &period {
        Some(p) => {
            let m = i128::try_from(p.to_integer()).expect("a small period");
            let y = wrap(&y, p);
            let top = BigRational::from_integer((m - m / 2).into());
            (if signed && y >= top { y - p } else { y }, Some(m))
        }
        None => (y, None),
    };
    let want = round_int(&y, r)
        .map(|v| m.map_or(v, |m| modulo(v, m, signed)))
        .filter(|v| (T2::MIN_INT..=T2::MAX_INT).contains(v));
    let what = format!("{x:?} {r:?}: {y}");
    let got = p.to::<O2, P2, T2>().map(|p| p.raw().into());
    assert_eq!(got, want.filter(|_| y.is_integer()), "to {what}");
    let got = p.to_rounded::<O2, P2, T2>(r).map(|p| p.raw().into());
    assert_eq!(got, want, "to_rounded {what}");
}

/// Radians into thousandths of a radian within a turn: 2000π of them, which no float is. A point inside the turn is
/// as a linear one; one outside is `None` exactly and else rounded, within the error of a period counted to 2⁻¹²⁶.
#[cfg(feature = "angle")]
pub(crate) fn radians(x: f64, r: Rounding) {
    use crate::reference::interval::{Interval, pi};
    use exact_units::origins::Angle;
    use exact_units::prefix::{Milli, One};
    use exact_units::units::Radian;
    if !x.is_finite() {
        return;
    }
    let p = Point::<Angle<Radian>, Fixed<Radian, One, f64>>::bounded(x);
    let y = repr(Repr::Float(x)) * q(1000, 1);
    let m = pi().mul(&Interval::of(2000, 1));
    let zero = q(0, 1);
    let to = p.to::<Angle<Radian>, Milli, f64>().map(Point::raw);
    let rounded = p.to_rounded::<Angle<Radian>, Milli, f64>(r).map(Point::raw);
    if y >= zero && y < m.lo {
        let (want, is) = round_float::<f64>(&y, r);
        assert_eq!(to, want.filter(|_| is), "{x}");
        assert_eq!(rounded, want, "{x} {r:?}");
        return;
    }
    assert_eq!(to, None, "{x}: outside the turn no exact value");
    let turns = (&y / &m.lo).floor();
    if turns.numer().bits() > 65 {
        assert_eq!(rounded, None, "{x}: too many turns to count");
    } else if turns.numer().bits() < 64 {
        let count = if turns < zero {
            -turns.clone()
        } else {
            turns.clone()
        };
        let slack = (count + q(1, 1)) * q(1, 10).pow(33);
        let at = |m: &BigRational, d: &BigRational| &y - &turns * m + d;
        let (lo, hi) = (at(&m.lo, &-slack.clone()), at(&m.lo, &slack));
        let got = rounded.expect("rounds");
        // many turns make the error wider than a step of f64, so values between the ends are right too
        let [lo, hi] = [&lo, &hi].map(|v| round_float::<f64>(v, r).0.expect("a turn fits an f64"));
        assert!(
            (lo..=hi).contains(&got) || got == 0.0,
            "{x} {r:?}: {got} not in {lo}..={hi}"
        );
    }
}

mod tests {
    use super::*;
    use crate::float_conv::strategies::float;
    use crate::strategy;
    use exact_units::prefix::{Centi, Kilo, Milli, One, Pow2};
    use proptest::prelude::*;

    const fn at(off: (i64, i64), step: (i64, i64)) -> Side {
        Side {
            off,
            step,
            period: None,
        }
    }

    const fn turn(off: (i64, i64), step: (i64, i64), period: (i64, i64)) -> Side {
        Side {
            off,
            step,
            period: Some(period),
        }
    }

    const NO: (i64, i64) = (0, 1);
    const ONE: (i64, i64) = (1, 1);
    const ICE: (i64, i64) = (27315, 100);
    const DEG: (i64, i64) = (360, 1);

    proptest! {
        #[test]
        fn floats_between_linear_origins(x in float(), r in strategy::mode()) {
            into_float::<Zero, One, f64, Ice, One, f64>(x, &at(NO, ONE), &at(ICE, ONE), r);
            into_float::<Ice, One, f64, Zero, One, f32>(x, &at(ICE, ONE), &at(NO, ONE), r);
            into_float::<Ice, Kilo, f64, Third, Rational<7, 5>, f64>(x, &at(ICE, (1000, 1)), &at((5, 3), (7, 5)), r);
            into_float::<Zero, One, f64, Zero, Milli, f64>(x, &at(NO, ONE), &at(NO, (1, 1000)), r);
            #[expect(clippy::cast_possible_truncation, reason = "an f32 input, the nearest")]
            let y = x as f32;
            into_float::<Third, Rational<1, 3>, f32, Ice, One, f64>(y, &at((5, 3), (1, 3)), &at(ICE, ONE), r);
            into_int::<Ice, One, f64, Zero, Centi, i32>(x, &at(ICE, ONE), &at(NO, (1, 100)), r);
            into_int::<Zero, One, f64, Third, Rational<1, 3>, u64>(x, &at(NO, ONE), &at((5, 3), (1, 3)), r);
        }

        #[test]
        fn ints_between_linear_origins(x in strategy::i64(), r in strategy::mode()) {
            into_float::<Ice, Centi, i64, Zero, One, f64>(x, &at(ICE, (1, 100)), &at(NO, ONE), r);
            into_float::<Ice, Centi, i64, Zero, One, f32>(x, &at(ICE, (1, 100)), &at(NO, ONE), r);
            into_int::<Ice, Centi, i64, Zero, One, i32>(x, &at(ICE, (1, 100)), &at(NO, ONE), r);
            into_int::<Third, Kilo, i64, Ice, Rational<7, 5>, i64>(x, &at((5, 3), (1000, 1)), &at(ICE, (7, 5)), r);
        }

        #[test]
        fn floats_into_a_period(x in float(), r in strategy::mode()) {
            into_float::<Zero, One, f64, Turn, One, f64>(x, &at(NO, ONE), &turn(NO, ONE, DEG), r);
            into_float::<Zero, One, f64, Turn, One, f32>(x, &at(NO, ONE), &turn(NO, ONE, DEG), r);
            into_float::<Third, Milli, f64, TurnAt, Kilo, f64>(x, &at((5, 3), (1, 1000)), &turn((1, 2), (1000, 1), DEG), r);
            into_float::<Zero, One, f64, Odd, Milli, f64>(x, &at(NO, ONE), &turn((-11, 4), (1, 1000), (7, 3)), r);
            into_int::<Zero, One, f64, Turn, One, i16>(x, &at(NO, ONE), &turn(NO, ONE, DEG), r);
            into_int::<Zero, One, f64, Turn, One, u16>(x, &at(NO, ONE), &turn(NO, ONE, DEG), r);
            into_int::<Zero, One, f64, Turn, Rational<360, 256>, i8>(x, &at(NO, ONE), &turn(NO, (360, 256), DEG), r);
            into_int::<Third, Milli, f64, Odd, Rational<1, 3>, i8>(x, &at((5, 3), (1, 1000)), &turn((-11, 4), (1, 3), (7, 3)), r);
        }

        #[test]
        fn ints_into_a_period(x in strategy::i64(), r in strategy::mode()) {
            into_float::<Third, Milli, i64, TurnAt, One, f64>(x, &at((5, 3), (1, 1000)), &turn((1, 2), ONE, DEG), r);
            into_int::<Zero, Milli, i64, Turn, One, i16>(x, &at(NO, (1, 1000)), &turn(NO, ONE, DEG), r);
            into_int::<Zero, Milli, i64, Turn, One, u16>(x, &at(NO, (1, 1000)), &turn(NO, ONE, DEG), r);
            into_int::<Third, Pow2<-3>, i64, Odd, Rational<1, 3>, i8>(x, &at((5, 3), (1, 8)), &turn((-11, 4), (1, 3), (7, 3)), r);
        }

        /// Around the ends of the period and its half, in quarter steps: where a rounding wraps.
        #[test]
        fn at_the_ends_of_a_period(k in -3i32..=3, d in -4i32..=4, ulps in -2i64..=2, r in strategy::mode()) {
            let x = f64::from(k) * 180.0 + f64::from(d) / 4.0;
            let x = f64::from_bits(x.to_bits().wrapping_add_signed(ulps));
            into_float::<Zero, One, f64, Turn, One, f64>(x, &at(NO, ONE), &turn(NO, ONE, DEG), r);
            into_float::<Zero, One, f64, Turn, One, f32>(x, &at(NO, ONE), &turn(NO, ONE, DEG), r);
            into_int::<Zero, One, f64, Turn, One, i16>(x, &at(NO, ONE), &turn(NO, ONE, DEG), r);
            into_int::<Zero, One, f64, Turn, One, u16>(x, &at(NO, ONE), &turn(NO, ONE, DEG), r);
        }
    }

    #[cfg(feature = "angle")]
    proptest! {
        #[test]
        fn radians_in_a_turn(x in prop_oneof![float(), -1.0e6..1.0e6f64, 0.0..6.3f64], r in strategy::mode()) {
            radians(x, r);
        }
    }

    /// 2⁵⁷ turns: three floats lie within the error, and the right one may be the middle one.
    #[cfg(feature = "angle")]
    #[test]
    fn radians_of_very_many_turns() {
        for r in [
            Rounding::Floor,
            Rounding::Ceil,
            Rounding::Truncate,
            Rounding::NearestEven,
        ] {
            radians(-873_887_658_546_416_600.0, r);
        }
    }
}
