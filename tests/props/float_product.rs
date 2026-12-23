//! Products of two numbers against the exact value, a big rational rounded once by the reference of [float_conv]:
//! into floats and integers, from floats, integers and one of each, up to the ends of 64 bits.
//!
//! [float_conv]: super::float_conv

use crate::float_conv::{Float, repr, round_float, round_int};
use exact_units::{Rounding, Storage};
use num_rational::BigRational;

/// Whether `x` is NaN or ±∞, which has no exact value.
fn finite<T: Storage>(x: T) -> bool {
    !matches!(x.to_repr(), exact_units::Repr::Float(f) if !f.is_finite())
}

/// `a · b · num / den` exactly.
fn product<A: Storage, B: Storage>(a: A, b: B, num: u128, den: u128) -> BigRational {
    repr(a.to_repr()) * repr(b.to_repr()) * BigRational::new(num.into(), den.into())
}

/// Asserts that `got` is `want` rounded once by `r` into the float `F`, `None` past its range.
fn assert_float<F: Float>(got: Option<F>, want: &BigRational, r: Rounding, what: &str) {
    assert_eq!(got.map(Into::into), round_float::<F>(want, r).0, "{what}");
}

/// Asserts that `got` is `want` rounded once by `r` into the integer `I`, `None` past its range.
fn assert_int<I: Storage + Into<i128>>(
    got: Option<I>,
    want: &BigRational,
    r: Rounding,
    what: &str,
) {
    let want = round_int(want, r).filter(|q| (I::MIN_INT..=I::MAX_INT).contains(q));
    assert_eq!(got.map(Into::into), want, "{what}");
}

#[cfg(all(feature = "levels", feature = "mechanical"))]
mod over {
    use super::{assert_float, assert_int, finite, product};
    use crate::float_conv::strategies::float;
    use crate::strategy;
    use exact_units::prefix::{Centi, Milli, Pow10, Rational};
    use exact_units::units::{Decibel, Loss, Meter, Per};
    use exact_units::{Fixed, Rounding, Storage};
    use proptest::prelude::*;

    /// A rate `a` in dB/m over a length `b`, in every scale whose factor is written beside it.
    fn over<A: Storage, B: Storage>(a: A, b: B, r: Rounding) {
        if !finite(a) || !finite(b) {
            return;
        }
        let what = format!("{:?} over {:?} {r:?}", a.to_repr(), b.to_repr());
        let rate = Fixed::<Per<Loss<Decibel>, Meter>, Milli, A>::try_new(a).unwrap();
        let length = Fixed::<Meter, Centi, B>::try_new(b).unwrap();
        // 10⁻⁵ into 10⁻³, 7/3 and 10³⁰
        let want = product(a, b, 1, 100);
        let get = rate.over::<Milli, f64, _, _, _>(length, r);
        assert_float(get.map(Fixed::get), &want, r, &what);
        let get = rate.over::<Milli, f32, _, _, _>(length, r);
        assert_float(get.map(Fixed::get), &want, r, &what);
        let get = rate.over::<Milli, i64, _, _, _>(length, r);
        assert_int(get.map(Fixed::get), &want, r, &what);
        let want = product(a, b, 3, 700_000);
        let get = rate.over::<Rational<7, 3>, i64, _, _, _>(length, r);
        assert_int(get.map(Fixed::get), &want, r, &what);
        let want = product(a, b, 10u128.pow(25), 1);
        let get = rate.over::<Pow10<-30>, f64, _, _, _>(length, r);
        assert_float(get.map(Fixed::get), &want, r, &what);
        let get = rate.over::<Pow10<-30>, i64, _, _, _>(length, r);
        assert_int(get.map(Fixed::get), &want, r, &what);
        let want = product(a, b, 1, 10u128.pow(35));
        let get = rate.over::<Pow10<30>, i64, _, _, _>(length, r);
        assert_int(get.map(Fixed::get), &want, r, &what);
    }

    proptest! {
        #[test]
        fn over_ints(a in strategy::i64(), b in strategy::i64(), r in strategy::mode()) {
            over(a, b, r);
            over(a.cast_unsigned(), b.cast_unsigned(), r);
        }

        #[test]
        fn over_floats(a in float(), b in float(), r in strategy::mode()) {
            over(a, b, r);
        }

        #[test]
        fn over_mixed(a in float(), b in strategy::i64(), r in strategy::mode()) {
            over(a, b, r);
            over(b, a, r);
        }
    }

    /// The ends, whose products are the longest of integers and past the range of floats.
    #[test]
    fn over_ends() {
        for r in crate::reference::MODES {
            over(i64::MIN, i64::MIN, r);
            over(u64::MAX, u64::MAX, r);
            over(f64::MAX, f64::MIN, r);
            over(5e-324, 5e-324, r);
            over(5e-324, i64::MIN, r);
        }
    }

    /// 0 · ∞ is NaN, no number; ∞ stays in a float and is refused by an integer.
    #[test]
    fn over_not_finite() {
        let rate = |x| Fixed::<Per<Loss<Decibel>, Meter>, Milli, f64>::try_new(x).unwrap();
        let length = |x| Fixed::<Meter, Milli, i32>::new(x);
        let r = Rounding::NearestEven;
        let inf = rate(f64::INFINITY);
        assert_eq!(inf.over::<Milli, f64, _, _, _>(length(0), r), None);
        let y = inf.over::<Milli, f64, _, _, _>(length(-2), r);
        assert_eq!(y.map(Fixed::get), Some(f64::NEG_INFINITY));
        assert_eq!(inf.over::<Milli, i64, _, _, _>(length(1), r), None);
    }
}
