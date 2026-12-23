//! Levels (LVL-3): dB ↔ Np in integers rounded against an exact reference (ln 10 to 30 digits), a literal in dB
//! into an Np storage, a loss negated into a gain and back by each overflow policy, the gain edge in floats, and
//! Beer-Lambert: absorbance, optical depth, μ against α, ε·l·c.
#![expect(
    clippy::arithmetic_side_effects,
    reason = "a test computes with the values it chose, which fit; an overflow fails the test"
)]

use super::reference::{LN10, LN10_DEN, round_div};
use exact_units::prefix::{Centi, Micro, Milli, Nano, One};
use exact_units::units::{
    Absorbance, Decibel, Loss, Meter, MolarCentimeter, MolePerLitre, Neper, OpticalDepth, Per,
};
use exact_units::{Fixed, Rounding, Saturating, Wrapping};

/// `base^k · steps`, where it is a whole number up to `u64::MAX`.
#[cfg(any(feature = "std", feature = "libm"))]
fn whole_power(base: i128, k: i64, steps: i128) -> Option<u64> {
    let p = base.checked_pow(u32::try_from(k.unsigned_abs()).ok()?);
    let y = if k >= 0 {
        p?.checked_mul(steps)?
    } else {
        let p = p?;
        (steps % p == 0).then(|| steps / p)?
    };
    u64::try_from(y).ok()
}

/// A level into an integer gain is the exact one or none: `x` cdB is `10^(x / 2000)` of V/V and `10^(x / 1000)` of
/// W/W, irrational unless the exponent is whole. The same from a float of dB, and for a loss of `-x`.
#[cfg(all(feature = "electrical", any(feature = "std", feature = "libm")))]
pub(crate) fn whole_gain(x: i32) {
    use exact_units::units::{Volt, Watt};
    type Root<P> = Fixed<Per<Volt, Volt>, P, u64>;
    type Power<P> = Fixed<Per<Watt, Watt>, P, u64>;
    let want = |per: i32, steps| {
        (x % per == 0)
            .then(|| whole_power(10, i64::from(x / per), steps))
            .flatten()
    };
    let level = Fixed::<Decibel, Centi, i32>::new(x);
    let loss = Fixed::<Loss<Decibel>, Centi, i32>::new(-x);
    let root: Option<Root<Micro>> = level.to_gain();
    let power: Option<Power<One>> = level.to_gain();
    let by_loss: Option<Root<Micro>> = loss.to_gain();
    assert_eq!(root.map(Fixed::get), want(2000, 1_000_000), "{x} cdB");
    assert_eq!(power.map(Fixed::get), want(1000, 1), "{x} cdB");
    assert_eq!(by_loss, root, "{x} cdB of loss");
    if x % 100 == 0 {
        let db = f64::from(x / 100);
        assert_eq!(Root::<Micro>::from_db(db), root, "{db} dB");
        assert_eq!(Power::<One>::from_db(db), power, "{db} dB");
        // the next float is no whole number of decades, though its gain in f64 is whole from 2^53 on
        assert_eq!(Power::<One>::from_db(db.next_up()), None, "past {db} dB");
    }
}

/// Whole and fractional stops into an integer gain: `2^(x / 8)` of a power, exact or none; nepers only at 0.
#[cfg(all(feature = "electrical", any(feature = "std", feature = "libm")))]
pub(crate) fn whole_gain_of_stops(x: i32) {
    use exact_units::prefix::Pow2;
    use exact_units::units::{Stop, Watt};
    let gain = Fixed::<Stop, Pow2<-3>, i32>::new(x).to_gain::<Per<Watt, Watt>, Micro, u64>();
    let want = (x % 8 == 0)
        .then(|| whole_power(2, i64::from(x / 8), 1_000_000))
        .flatten();
    assert_eq!(gain.map(Fixed::get), want, "{x}/8 stops");
    let gain = Fixed::<Neper, Milli, i32>::new(x).to_gain::<Per<Watt, Watt>, Micro, u64>();
    assert_eq!(
        gain.map(Fixed::get),
        (x == 0).then_some(1_000_000),
        "{x} mNp"
    );
}

/// `x` hundredths of a dB into µNp, rounded by `r`: `x · ln10 · 500` exactly (1 dB is ln10/20 Np), and the same for
/// a loss.
pub(crate) fn db_to_np(x: i16, r: Rounding) {
    let want = round_div(i128::from(x) * 500 * LN10, LN10_DEN, r);
    let got = Fixed::<Decibel, Centi, i16>::new(x).convert_rounded::<Neper, Micro, i32>(r);
    assert_eq!(
        got.map(|f| i128::from(f.get())),
        Some(want),
        "{x} cdB {r:?}"
    );
    let loss =
        Fixed::<Loss<Decibel>, Centi, i16>::new(x).convert_rounded::<Loss<Neper>, Micro, i32>(r);
    assert_eq!(
        loss.map(|f| i128::from(f.get())),
        Some(want),
        "{x} cdB of loss {r:?}"
    );
}

/// `x` µNp into hundredths of a dB, rounded by `r`: `x · 2 · 10²⁶ / ln10` exactly; `None` only past `i16`.
pub(crate) fn np_to_db(x: i32, r: Rounding) {
    let want = round_div(i128::from(x) * 2 * 10_i128.pow(26), LN10, r);
    let got = Fixed::<Neper, Micro, i32>::new(x).convert_rounded::<Decibel, Centi, i16>(r);
    let fits = i16::try_from(want).ok();
    assert_eq!(got.map(Fixed::get), fits, "{x} µNp {r:?}");
}

/// A literal of `num` hundredths of a dB in an Np storage of µNp: the nearest stored value, ties to even, as
/// `fixed!(17.7 in Decibel)` lands it.
pub(crate) fn literal_in_db(num: i32) {
    let want = round_div(
        i128::from(num) * 500 * LN10,
        LN10_DEN,
        Rounding::NearestEven,
    );
    let got = Fixed::<Neper, Micro, i64>::from_decimal_in_rounded::<Decibel>(
        exact_units::literal::Decimal::new(i64::from(num), -2),
        Rounding::NearestEven,
    );
    assert_eq!(i128::from(got.get()), want, "{num} cdB");
}

/// A gain negated into a loss and back is the same, by each policy; at `MIN` the loss saturates to `MAX` or wraps to
/// `MIN`.
pub(crate) fn loss_round_trip(x: i16) {
    let s = Fixed::<Decibel, Centi, i16, Saturating>::of(x);
    let loss = s.as_loss();
    assert_eq!(loss.get(), x.saturating_neg());
    if x != i16::MIN {
        assert_eq!(loss.as_gain(), s);
    }
    let w = Fixed::<Decibel, Centi, i16, Wrapping>::of(x);
    assert_eq!(w.as_loss().get(), x.wrapping_neg());
    assert_eq!(w.as_loss().as_gain(), w);
}

/// `x` mAU into mτ, rounded by `r`: `x · ln10` exactly.
pub(crate) fn absorbance_to_depth(x: i16, r: Rounding) {
    let want = round_div(i128::from(x) * LN10, LN10_DEN, r);
    let got =
        Fixed::<Absorbance, Milli, i16>::new(x).convert_rounded::<OpticalDepth, Milli, i32>(r);
    assert_eq!(
        got.map(|f| i128::from(f.get())),
        Some(want),
        "{x} mAU {r:?}"
    );
}

/// `x` µτ into mAU, rounded by `r`: `x · 10²⁶ / ln10` exactly; `None` only past `i16`.
pub(crate) fn depth_to_absorbance(x: i32, r: Rounding) {
    let want = round_div(i128::from(x) * 10_i128.pow(26), LN10, r);
    let got =
        Fixed::<OpticalDepth, Micro, i32>::new(x).convert_rounded::<Absorbance, Milli, i16>(r);
    let fits = i16::try_from(want).ok();
    assert_eq!(got.map(Fixed::get), fits, "{x} µτ {r:?}");
}

/// `x` mAU are `x` cdB of loss, and `x` mτ/m are `x / 2` mNp/m rounded by `r`, or `500 · x` µNp/m with no rounding.
pub(crate) fn power_and_field(x: i16, r: Rounding) {
    let db = Fixed::<Absorbance, Milli, i16>::new(x).convert::<Loss<Decibel>, Centi, i16>();
    assert_eq!(db.map(Fixed::get), Some(x), "{x} mAU");
    let halved = Fixed::<Per<OpticalDepth, Meter>, Milli, i16>::new(x)
        .convert_rounded::<Per<Loss<Neper>, Meter>, Milli, i16>(r);
    let want = round_div(i128::from(x), 2, r);
    assert_eq!(
        halved.map(|f| i128::from(f.get())),
        Some(want),
        "{x} mτ/m {r:?}"
    );
    let exact =
        Fixed::<Per<OpticalDepth, Meter>, Milli, i32>::new(i32::from(x))
            .convert::<Per<Loss<Neper>, Meter>, Micro, i32>();
    assert_eq!(exact.map(Fixed::get), Some(i32::from(x) * 500), "{x} mτ/m");
}

/// `A = ε·l·c`: ε in AU/(M·cm), `l` in mm, `c` in µM is `ε · l · c · 100` nAU, exactly.
pub(crate) fn molar_product(epsilon: u8, l: u8, c: u8) {
    let want = u32::from(epsilon) * u32::from(l) * u32::from(c) * 100;
    let e = Fixed::<Per<Absorbance, MolarCentimeter>, One, u32>::new(u32::from(epsilon));
    let path = Fixed::<Meter, Milli, u32>::new(u32::from(l));
    let conc = Fixed::<MolePerLitre, Micro, u32>::new(u32::from(c));
    let a = (e * path * conc).convert::<Absorbance, Nano, u32>();
    assert_eq!(a.map(Fixed::get), Some(want), "{epsilon} {l} {c}");
}

/// `a` mdB/m of loss over `b` cm is `a · b / 100` mdB of loss exactly, rounded by `r`, at a rounding step too.
pub(crate) fn rate_over(a: i16, b: i16, r: Rounding) {
    let p = i128::from(a) * i128::from(b);
    let want = round_div(p, 100, r);
    let rate = Fixed::<Per<Loss<Decibel>, Meter>, Milli, i16>::new(a);
    let length = Fixed::<Meter, Centi, i16>::new(b);
    let got: Option<Fixed<Loss<Decibel>, Milli, i32>> = rate.over(length, r);
    let got = got.map(|f| i128::from(f.get()));
    assert_eq!(got, Some(want), "{a} mdB/m over {b} cm {r:?}");
}

/// A voltage gain of `n` is `200 · lg n` tenths of a dB, rounded by `r` against `f64`'s `log10`, and the same negated
/// as a loss. A power of ten is a whole number of dB in every mode (`to_level` takes `log10` for a step that is a
/// fraction of a dB). `None` for 0.
#[cfg(any(feature = "std", feature = "libm"))]
pub(crate) fn gain_to_level(n: u16, r: Rounding) {
    use exact_units::{prefix::Deci, units::Volt};
    let v = Fixed::<Per<Volt, Volt>, One, u16>::new(n);
    let db: Option<Fixed<Decibel, Deci, i32>> = v.to_level(r);
    let loss: Option<Fixed<Loss<Decibel>, Deci, i32>> = v.to_level(r);
    if n == 0 {
        assert_eq!(db, None);
        assert_eq!(loss, None);
        return;
    }
    let x = 200.0 * f64::from(n).log10();
    let (db, loss) = (db.map(Fixed::get), loss.map(Fixed::get));
    if matches!(n, 1 | 10 | 100 | 1000 | 10000) {
        assert_eq!(db.map(f64::from), Some(x), "{n} V/V {r:?}");
        assert_eq!(loss.map(f64::from), Some(-x), "{n} V/V {r:?}");
    }
    let tol = 1e-9;
    super::reference::assert_rounded_f64(x, tol, r, db.map(i128::from), "dB");
    super::reference::assert_rounded_f64(-x, tol, r, loss.map(i128::from), "dB of loss");
}

/// Every i16 of cdB through every mode, and of µNp back: what the proptests sample for i32, in full.
#[cfg(not(kani))]
#[test]
fn every_i16() {
    for x in i16::MIN..=i16::MAX {
        for r in super::reference::MODES {
            db_to_np(x, r);
            np_to_db(i32::from(x), r);
        }
        loss_round_trip(x);
        for r in super::reference::MODES {
            absorbance_to_depth(x, r);
            depth_to_absorbance(i32::from(x), r);
            power_and_field(x, r);
        }
        if x % 7 == 0 {
            literal_in_db(i32::from(x));
        }
    }
}

/// Every gain of a `u16` to a level, by every mode.
#[cfg(all(not(kani), any(feature = "std", feature = "libm")))]
#[test]
fn level_edges_whole() {
    for n in u16::MIN..=u16::MAX {
        for r in super::reference::MODES {
            gain_to_level(n, r);
        }
    }
}

/// Every pair of `i8` through `over`, by every mode.
#[cfg(not(kani))]
#[test]
fn over_whole() {
    for a in i8::MIN..=i8::MAX {
        for b in i8::MIN..=i8::MAX {
            for r in super::reference::MODES {
                rate_over(i16::from(a), i16::from(b), r);
            }
        }
    }
}

#[cfg(not(any(kani, fuzzing)))]
mod tests {
    use super::*;
    use crate::strategy;
    #[cfg(any(feature = "std", feature = "libm"))]
    use exact_units::units::{Volt, Watt};
    use proptest::prelude::*;

    #[cfg(any(feature = "std", feature = "libm"))]
    /// A gain from 10⁻⁹ to 10⁹.
    fn gain() -> impl Strategy<Value = f64> {
        (-9.0f64..9.0).prop_map(|e| 10f64.powf(e))
    }

    /// Every level from -400 dB to 400 dB in hundredths, and every eighth of a stop to ±100.
    #[cfg(all(feature = "electrical", any(feature = "std", feature = "libm")))]
    #[test]
    fn whole_gains() {
        for x in -40_000..=40_000 {
            whole_gain(x);
        }
        for x in -800..=800 {
            whole_gain_of_stops(x);
        }
    }

    /// A gain past the largest float is none, not infinite.
    #[cfg(all(feature = "electrical", any(feature = "std", feature = "libm")))]
    #[test]
    fn gains_past_a_float() {
        use exact_units::units::Watt;
        type G<T> = Fixed<Per<Watt, Watt>, One, T>;
        assert_eq!(G::<f64>::from_db(4000.0), None);
        assert_eq!(G::<f64>::from_np(400.0), None);
        assert_eq!(G::<f32>::from_db(400.0), None);
        assert_eq!(G::<f32>::from_db_f32(400.0), None);
        assert_eq!(G::<f32>::from_np_f32(50.0), None);
        let level = Fixed::<Decibel, One, f64>::bounded(4000.0);
        assert_eq!(level.to_gain::<Per<Watt, Watt>, One, f64>(), None);
    }

    proptest! {
        #[test]
        fn rate_over_i16(a in strategy::i16(), b in strategy::i16(), r in strategy::mode()) {
            rate_over(a, b, r);
        }

        #[test]
        fn np_to_db_i32(x in strategy::i32(), r in strategy::mode()) {
            np_to_db(x, r);
        }

        /// µNp within a few steps of a half cdB, `(2k + 1) · ln10 / (4 · 10²⁶)`: where a rounding by a factor with
        /// ln 10 in it can go the wrong way, which random inputs rarely reach.
        #[test]
        fn np_to_db_near_half(k in -16_000i128..16_000, d in -3i128..=3, r in strategy::mode()) {
            let x = (2 * k + 1) * LN10 / (4 * 10_i128.pow(26)) + d;
            np_to_db(i32::try_from(x).unwrap(), r);
        }

        /// Literals up to ±10 kdB: the reference's product with ln 10 stays in `i128`.
        #[test]
        fn literal_in_db_wide(num in -1_000_000i32..=1_000_000) {
            literal_in_db(num);
        }

        #[test]
        fn depth_to_absorbance_i32(x in strategy::i32(), r in strategy::mode()) {
            depth_to_absorbance(x, r);
        }

        /// µτ within a few steps of a half mAU, `(2k + 1) · ln10 / (2 · 10²⁶)`, as in `np_to_db_near_half`.
        #[test]
        fn depth_to_absorbance_near_half(k in -16_000i128..16_000, d in -3i128..=3, r in strategy::mode()) {
            let x = (2 * k + 1) * LN10 / (2 * 10_i128.pow(26)) + d;
            depth_to_absorbance(i32::try_from(x).unwrap(), r);
        }

        #[test]
        fn molar_product_u8(epsilon: u8, l: u8, c: u8) {
            molar_product(epsilon, l, c);
        }

        /// A transmittance to A and τ against `f64`'s own lg and ln, its root-power twin to the same A, and back.
        #[cfg(any(feature = "std", feature = "libm"))]
        #[test]
        fn transmittance_edge(g in gain()) {
            let t = Fixed::<Per<Watt, Watt>, One, f64>::bounded(g);
            let a: Fixed<Absorbance, One, f64> = t.to_level(Rounding::NearestEven).unwrap();
            let tau: Fixed<OpticalDepth, One, f64> = t.to_level(Rounding::NearestEven).unwrap();
            prop_assert!((a.get() + g.log10()).abs() <= 1e-12, "{g}: {}", a.get());
            prop_assert!((tau.get() + g.ln()).abs() <= 1e-12, "{g}: {}", tau.get());
            let v = Fixed::<Per<Volt, Volt>, One, f64>::bounded(g.sqrt());
            let av: Fixed<Absorbance, One, f64> = v.to_level(Rounding::NearestEven).unwrap();
            prop_assert!((av.get() - a.get()).abs() <= 1e-12, "{g}: {}", av.get());
            let back: Fixed<Per<Watt, Watt>, One, f64> = tau.to_gain().unwrap();
            prop_assert!((back.get() / g - 1.0).abs() < 1e-13, "{g}: {}", back.get());
            let back: Fixed<Per<Watt, Watt>, One, f64> = a.to_gain().unwrap();
            prop_assert!((back.get() / g - 1.0).abs() < 1e-13, "{g}: {}", back.get());
        }

        /// A gain to a level and back is the gain within a few ulps, a loss is the gain's negation, and a power
        /// gain has the level of its root-power twin.
        #[cfg(any(feature = "std", feature = "libm"))]
        #[test]
        fn gain_edge(g in gain()) {
            let v = Fixed::<Per<Volt, Volt>, One, f64>::bounded(g);
            let db: Fixed<Decibel, One, f64> = v.to_level(Rounding::NearestEven).unwrap();
            let back: Fixed<Per<Volt, Volt>, One, f64> = db.to_gain().unwrap();
            prop_assert!((back.get() / g - 1.0).abs() < 1e-13, "{g}: {}", back.get());
            let loss: Fixed<Loss<Neper>, One, f64> = v.to_level(Rounding::NearestEven).unwrap();
            let np: Fixed<Neper, One, f64> = v.to_level(Rounding::NearestEven).unwrap();
            prop_assert_eq!(loss.get().to_bits(), (-np.get()).to_bits());
            let p = Fixed::<Per<Watt, Watt>, One, f64>::bounded(g * g);
            let pdb: Fixed<Decibel, One, f64> = p.to_level(Rounding::NearestEven).unwrap();
            prop_assert!((pdb.get() - db.get()).abs() <= 1e-12 * db.get().abs().max(1.0));
        }
    }
}

#[cfg(kani)]
mod proofs {
    use super::*;

    /// Every i16 gain into a loss and back, by both policies.
    #[kani::proof]
    fn loss_round_trip_i16() {
        loss_round_trip(kani::any());
    }

    /// Every i16 of mAU into cdB of loss and of mτ/m into Np/m, nearest even.
    #[kani::proof]
    fn power_and_field_i16() {
        power_and_field(kani::any(), Rounding::NearestEven);
    }
}
