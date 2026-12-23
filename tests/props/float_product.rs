//! Products, quotients and complex products against the exact value, a big rational rounded once by the reference of [float_conv]:
//! into floats and integers, from floats, integers and one of each, up to the ends of 64 bits.
//!
//! [float_conv]: super::float_conv

#![expect(
    clippy::arithmetic_side_effects,
    reason = "a test computes with the values it chose in big rationals, which don't overflow"
)]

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

#[cfg(feature = "electrical")]
mod into {
    use super::{assert_float, assert_int, finite, product};
    use crate::float_conv::strategies::float;
    use crate::float_conv::{Float, repr};
    use crate::strategy;
    use exact_units::prefix::{Milli, One, Pow10, Rational};
    use exact_units::units::{Ampere, Per, Times, Volt};
    use exact_units::{Complex, Fixed, FixedScale, Rounding, Storage};
    use num_rational::BigRational;
    use proptest::prelude::*;

    type Product<P3, T3> = Fixed<Times<Volt, Ampere>, P3, T3>;
    type Quotient<P3, T3> = Fixed<Per<Volt, Ampere>, P3, T3>;

    /// `a` mV times and over `b` A, each times `num / den`: the product, and the quotient unless `b` is 0.
    fn wants<T: Storage>(a: T, b: T, num: u128, den: u128) -> (BigRational, Option<BigRational>) {
        let f = BigRational::new(num.into(), den.into());
        let d = repr(b.to_repr());
        let q = (d != BigRational::from_integer(0.into())).then(|| repr(a.to_repr()) / d * f);
        (product(a, b, num, den), q)
    }

    /// `a` mV times and over `b` A, in the float `F` of `P3`, a millivolt-ampere (and a millivolt per ampere) being
    /// `num / den` of it. A zero divisor is `None`.
    fn into<T: Storage, P3: FixedScale, F: Float>(a: T, b: T, num: u128, den: u128, r: Rounding) {
        if !finite(a) || !finite(b) {
            return;
        }
        let what = format!(
            "{:?} and {:?} · {num}/{den} {r:?}",
            a.to_repr(),
            b.to_repr()
        );
        let x = Fixed::<Volt, Milli, T>::try_new(a).unwrap();
        let y = Fixed::<Ampere, One, T>::try_new(b).unwrap();
        let (wp, wq) = wants(a, b, num, den);
        let p: Option<Product<P3, F>> = x.times_into(y, r);
        assert_float(p.map(Fixed::get), &wp, r, &what);
        let q: Option<Quotient<P3, F>> = x.per_into(y, r);
        match wq {
            Some(want) => assert_float(q.map(Fixed::get), &want, r, &what),
            None => assert_eq!(q, None, "{what}"),
        }
    }

    /// As [into], floats into an `i64`.
    fn into_int<T: Storage + Float, P3: FixedScale>(a: T, b: T, num: u128, den: u128, r: Rounding) {
        if !finite(a) || !finite(b) {
            return;
        }
        let what = format!(
            "{:?} and {:?} · {num}/{den} {r:?}",
            a.to_repr(),
            b.to_repr()
        );
        let x = Fixed::<Volt, Milli, T>::try_new(a).unwrap();
        let y = Fixed::<Ampere, One, T>::try_new(b).unwrap();
        let (wp, wq) = wants(a, b, num, den);
        let p: Option<Product<P3, i64>> = x.times_into(y, r);
        assert_int(p.map(Fixed::get), &wp, r, &what);
        let q: Option<Quotient<P3, i64>> = x.per_into(y, r);
        match wq {
            Some(want) => assert_int(q.map(Fixed::get), &want, r, &what),
            None => assert_eq!(q, None, "{what}"),
        }
    }

    fn all_ints<T: Storage + Float>(a: T, b: T, r: Rounding) {
        into_int::<T, Milli>(a, b, 1, 1, r);
        into_int::<T, Rational<7, 3>>(a, b, 3, 7000, r);
        into_int::<T, Pow10<-30>>(a, b, 10u128.pow(27), 1, r);
    }

    fn all<T: Storage>(a: T, b: T, r: Rounding) {
        into::<T, Milli, f64>(a, b, 1, 1, r);
        into::<T, One, f32>(a, b, 1, 1000, r);
        into::<T, Rational<7, 3>, f64>(a, b, 3, 7000, r);
        // a divisor past 128 bits
        into::<T, Pow10<35>, f64>(a, b, 1, 10u128.pow(38), r);
        into::<T, Pow10<-30>, f32>(a, b, 10u128.pow(27), 1, r);
    }

    /// Both parts of `(a + jb) · (c + jd)` or of the product with the conjugate, in thousandths, into `F` and `i64`.
    fn complex<F: Float + exact_units::ComplexStorage>(z: [f64; 4], conj: bool, r: Rounding) {
        if z.iter().any(|x| !x.is_finite()) {
            return;
        }
        let [a, b, c, d] = z;
        let x = Complex::<Volt, Milli, f64>::try_new(a, b).unwrap();
        let y = Complex::<Ampere, One, f64>::try_new(c, d).unwrap();
        let p = |u: f64, v: f64| product(u, v, 1, 1000);
        let (re, im) = if conj {
            (p(a, c) + p(b, d), p(b, c) - p(a, d))
        } else {
            (p(a, c) - p(b, d), p(a, d) + p(b, c))
        };
        let what = format!("{z:?} {conj} {r:?}");
        let got: Option<Complex<_, One, F>> = if conj {
            x.times_conj_into(y, r)
        } else {
            x.times_into(y, r)
        };
        let (wr, wi) = (
            crate::float_conv::round_float::<F>(&re, r).0,
            crate::float_conv::round_float::<F>(&im, r).0,
        );
        let got = got.map(|z| {
            let (re, im) = z.get();
            (re.into(), im.into())
        });
        assert_eq!(got, wr.zip(wi), "{what}");
    }

    /// Numbers whose products cancel to their last bits: `x` and a few ulps from it.
    fn close() -> impl Strategy<Value = [f64; 4]> {
        (float(), float(), -3i64..=3, -3i64..=3).prop_map(|(x, y, i, j)| {
            let by = |x: f64, d| f64::from_bits(x.to_bits().wrapping_add_signed(d));
            [x, by(x, i), y, by(y, j)]
        })
    }

    proptest! {
        #[test]
        fn floats(a in float(), b in float(), r in strategy::mode()) {
            all(a, b, r);
            all_ints(a, b, r);
            #[expect(clippy::cast_possible_truncation, reason = "f32 inputs, the nearest")]
            let (a, b) = (a as f32, b as f32);
            all(a, b, r);
            all_ints(a, b, r);
        }

        #[test]
        fn ints(a in strategy::i64(), b in strategy::i64(), r in strategy::mode()) {
            all(a, b, r);
            all(a.cast_unsigned(), b.cast_unsigned(), r);
        }

        #[test]
        fn complex_floats(a in float(), b in float(), c in float(), d in float(), conj in any::<bool>(), r in strategy::mode()) {
            complex::<f64>([a, b, c, d], conj, r);
            complex::<f32>([a, b, c, d], conj, r);
        }

        #[test]
        fn complex_close(z in close(), conj in any::<bool>(), r in strategy::mode()) {
            complex::<f64>(z, conj, r);
            complex::<f32>(z, conj, r);
        }
    }

    /// ±∞ as IEEE 754 has it: ∞ · 0 is no number, 1 / ∞ is 0, and a finite product adds nothing to it however large.
    #[test]
    fn not_finite() {
        let r = Rounding::NearestEven;
        let v = |x| Fixed::<Volt, One, f64>::try_new(x).unwrap();
        let a = |x| Fixed::<Ampere, One, f64>::try_new(x).unwrap();
        let inf = f64::INFINITY;
        let p = |x, y| {
            v(x).times_into::<_, _, _, One, f64>(a(y), r)
                .map(Fixed::get)
        };
        let q = |x, y| v(x).per_into::<_, _, _, One, f64>(a(y), r).map(Fixed::get);
        assert_eq!(p(inf, 0.0), None);
        assert_eq!(p(-inf, 2.0), Some(-inf));
        assert_eq!(q(1.0, inf), Some(0.0));
        assert_eq!(q(inf, inf), None);
        assert_eq!(q(inf, 0.0), None);
        assert_eq!(v(inf).times_into::<_, _, _, One, i32>(a(1.0), r), None);
        let z = Complex::<Volt, One, f64>::try_new(1e300, inf).unwrap();
        let y = Complex::<Ampere, One, f64>::try_new(1e300, 1.0).unwrap();
        // re = 1e600 − ∞
        let z = z.times_into::<_, _, _, One, f64>(y, r).map(Complex::get);
        assert_eq!(z, Some((-inf, inf)));
    }
}
