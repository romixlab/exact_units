//! Complex power (ISO 80000-6): `S = V · I*` of RMS voltage and current phasors, as [Complex]`<VoltAmpere, ..>`.
//! [active](Complex::active) reads its real part in [Watt] (active power, `P`), [reactive](Complex::reactive) its
//! imaginary part in [Var] (reactive power, `Q`), [apparent](Complex::apparent) `|S|` in VA (apparent power, `S`),
//! and [power_factor](Complex::power_factor) `P / S` as a plain [Ratio] (the power factor, `λ`).
//!
//! `S = V · I*` assumes RMS phasors, as IEC 60050 does; a peak-phasor convention takes half of this.
//!
//! ```
//! # #[cfg(all(feature = "electrical", feature = "dimensionless"))] {
//! use exact_units::{Complex, prefix::One, q, units::{Ampere, Volt}};
//!
//! // 230 V at 0°, 10 A lagging 30° behind it: 10·cos 30° − 10j·sin 30°
//! let v = Complex::<Volt, One, f64>::bounded(230.0, 0.0);
//! let i = Complex::<Ampere, One, f64>::bounded(10.0 * 0.75f64.sqrt(), -5.0);
//! let s = v.apparent_power(i);
//! assert_eq!(s.active().get().round(), 1992.0); // active power, W
//! assert_eq!(s.reactive().get(), 1150.0); // reactive power, var
//! assert_eq!(s.apparent().unwrap().get().round(), 2300.0); // |S|, VA
//! assert!(s.power_factor().unwrap().is_in(q!(86.60254... %))); // cos 30°
//! # }
//! ```
//!
//! A reactive power never converts to a plain watt, nor an apparent one: two different kinds of one dimension.
//!
//! ```compile_fail
//! use exact_units::{Fixed, prefix::One, units::{Var, Watt}};
//! let _ = Fixed::<Var, One, f64>::bounded(500.0).convert::<Watt, One, f64>();
//! ```
//!
//! ```compile_fail
//! use exact_units::{Fixed, prefix::One, units::{VoltAmpere, Watt}};
//! let _ = Fixed::<VoltAmpere, One, f64>::bounded(2300.0).convert::<Watt, One, f64>();
//! ```

use super::{Complex, ComplexStorage, NormStorage, Policy, Undefined};
use crate::prefix::{One, Product};
use crate::units::{Ampere, Ratio, Var, Volt, VoltAmpere, Watt};
use crate::{Fixed, FixedScale, Repr, Storage, Unit, Unlimited};

/// `VA` and `var` share the watt's dimension (kg·m²·s⁻³), and `VA` is the dimension of `Volt · Ampere`: checked at
/// compile time, as the product table does for `Watt` (`Volt * Ampere = Watt` in `products.rs`).
const _: () = {
    assert!(
        <crate::units::Times<Volt, Ampere>>::DIM.same_typed(VoltAmpere::DIM),
        "VoltAmpere: SI exponents differ from Volt * Ampere"
    );
    assert!(
        VoltAmpere::DIM.same_typed(Watt::DIM),
        "VoltAmpere: SI exponents differ from Watt"
    );
    assert!(
        Var::DIM.same_typed(Watt::DIM),
        "Var: SI exponents differ from Watt"
    );
};

/// The number as an `f64`, for a sqrt and a ratio that are never exact.
#[inline(always)]
fn to_f64<T: Storage>(x: T) -> f64 {
    match x.to_repr() {
        #[expect(
            clippy::as_conversions,
            clippy::cast_precision_loss,
            reason = "never exact anyway, as documented"
        )]
        Repr::Int(i) => i as f64,
        Repr::Float(f) => f,
    }
}

/// `|re + j·im|` of the raw numbers, in the scale and unit they are already in: `norm_sqr` is exact, its square
/// root isn't.
#[inline(always)]
fn magnitude_f64<T: NormStorage>(re: T, im: T) -> f64 {
    crate::num::sqrt_f64(to_f64(T::norm_sqr(re, im)))
}

/// `√n` where it is a whole number, for a norm of an integer storage: at most 2⁶³, so the root is taken in 64 bits.
fn whole_root(n: i128) -> Option<i128> {
    let n = u64::try_from(n).ok()?;
    let root = n.isqrt();
    (root.checked_mul(root)? == n).then_some(i128::from(root))
}

impl<P: FixedScale, T: ComplexStorage, B: Unlimited<T> + Policy<T>> Complex<Volt, P, T, B> {
    /// `S = V · I*`, the complex power of an RMS voltage and current phasor (ISO 80000-6), as
    /// `Complex<VoltAmpere, ..>`: [active](Complex::active), [reactive](Complex::reactive) and
    /// [apparent](Complex::apparent) read its parts and magnitude, [power_factor](Complex::power_factor) their
    /// ratio. A peak-phasor convention takes ½ of this; see the [module](crate::complex) for the assumed
    /// convention.
    #[inline(always)]
    #[expect(
        clippy::arithmetic_side_effects,
        reason = "Complex's `*` by the policy B, which says what overflow does"
    )]
    pub fn apparent_power<P2: FixedScale>(
        self,
        i: Complex<Ampere, P2, T, B>,
    ) -> Complex<VoltAmpere, Product<P, P2>, T, B::Out> {
        let s = self * i.conj();
        Complex::of_unchecked(s.re, s.im)
    }
}

impl<P, T: ComplexStorage, B: Unlimited<T>> Complex<VoltAmpere, P, T, B> {
    /// The active power, `Re(S)`, in [Watt] (ISO 80000-6's `P`).
    #[inline(always)]
    pub const fn active(self) -> Fixed<Watt, P, T, B> {
        Fixed::new_unchecked(self.re)
    }

    /// The reactive power, `Im(S)`, in [Var] (ISO 80000-6's `Q`).
    #[inline(always)]
    pub const fn reactive(self) -> Fixed<Var, P, T, B> {
        Fixed::new_unchecked(self.im)
    }
}

impl<P, T: NormStorage, B: Unlimited<T>> Complex<VoltAmpere, P, T, B> {
    /// The apparent power, `|S|`, in VA (ISO 80000-6's `S`). An integer `T` gives the root only where it is whole (a
    /// Pythagorean triple), decided on the exact `norm_sqr` in integers, and `None` otherwise or where it doesn't fit
    /// `T`. A float `T` gives the root rounded, as every float operation is, `None` where that is past its largest
    /// float; `|S|²` past it is no matter.
    ///
    /// ```
    /// # #[cfg(feature = "electrical")] {
    /// use exact_units::{Complex, prefix::One, units::VoltAmpere};
    /// let s = |re, im| Complex::<VoltAmpere, One, i32>::new(re, im).apparent().map(|s| s.get());
    /// assert_eq!(s(3 << 28, 4 << 28), Some(5 << 28));
    /// assert_eq!(s(1 << 30, 1), None); // √(2⁶⁰ + 1) is no whole number, though its nearest f64 is 2³⁰
    /// # }
    /// ```
    pub fn apparent(self) -> Option<Fixed<VoltAmpere, P, T, B>> {
        let root = match T::norm_sqr(self.re, self.im).to_repr() {
            Repr::Int(n) => T::from_int(whole_root(n)?)?,
            // from the parts: the square may be past the float's range where the root isn't
            Repr::Float(_) => float_root(to_f64(self.re), to_f64(self.im))?,
        };
        Fixed::from_number(root)
    }

    /// The power factor, `cos φ = P / |S|` (ISO 80000-6's `λ`), a plain [Ratio]: 1 for a resistive load, 0 for a
    /// purely reactive one, −1 for a source (a load that delivers power). [Undefined::NoApparentPower] where `S`
    /// is 0 (0 / 0). An infinite part of a float `S` gives ±1 (active) or 0 (reactive), both infinite
    /// [Undefined::InfinitePower]; a finite `S` too large for `|S|²` in the float is scaled by a power of two
    /// first, which doesn't change the ratio.
    ///
    /// ```
    /// # #[cfg(all(feature = "electrical", feature = "dimensionless"))] {
    /// use exact_units::{Complex, Undefined, prefix::One, units::VoltAmpere};
    /// let idle = Complex::<VoltAmpere, One, i32>::new(0, 0);
    /// assert_eq!(idle.power_factor(), Err(Undefined::NoApparentPower));
    /// let huge = Complex::<VoltAmpere, One, f64>::bounded(3e300, 4e300);
    /// assert!((huge.power_factor().unwrap().get() - 0.6).abs() < 1e-15);
    /// # }
    /// ```
    pub fn power_factor(self) -> Result<Fixed<Ratio, One, f64>, Undefined> {
        let (p, q) = (to_f64(self.re), to_f64(self.im));
        if p == 0.0 && q == 0.0 {
            return Err(Undefined::NoApparentPower);
        }
        let lambda = if T::IS_FLOAT {
            float_power_factor(p, q)?
        } else {
            // the exact |S|², rounded once to an f64: nonzero, as S is
            p / magnitude_f64(self.re, self.im)
        };
        Ok(Fixed::from_nan_free(lambda))
    }
}

/// `p / |p + j·q|` of two floats, not both zero, in `f64`: the parts of an `f32` square without overflow there, an
/// `f64`'s are scaled by an exact power of two first where `p² + q²` would overflow or lose its digits.
fn float_power_factor(p: f64, q: f64) -> Result<f64, Undefined> {
    match (p.is_infinite(), q.is_infinite()) {
        (true, true) => Err(Undefined::InfinitePower),
        (true, false) => Ok(if p > 0.0 { 1.0 } else { -1.0 }),
        (false, true) => Ok(0.0),
        (false, false) => {
            let s = square_scale(p, q);
            let (p, q) = (p * s, q * s);
            Ok(p / crate::num::sqrt_f64(p * p + q * q))
        }
    }
}

/// A power of two that brings the squares of `p` and `q` into range, 1 where they are: 2^±600 lands the larger part
/// within 2^±510 of 1, as only its exponent moves.
fn square_scale(p: f64, q: f64) -> f64 {
    let m = p.abs().max(q.abs());
    if m > TWO_POW_510 {
        1.0 / TWO_POW_600
    } else if m < 1.0 / TWO_POW_510 {
        TWO_POW_600
    } else {
        1.0
    }
}

/// `|p + j·q|` in the float `T`: `None` where finite parts have one past its largest float.
fn float_root<T: Storage>(p: f64, q: f64) -> Option<T> {
    if p.is_infinite() || q.is_infinite() {
        return T::from_float(f64::INFINITY);
    }
    let s = square_scale(p, q);
    let (a, b) = (p * s, q * s);
    let root = crate::num::sqrt_f64(a * a + b * b) / s;
    if root.is_infinite() {
        return None;
    }
    T::from_float(root)
}

/// 2^510, exactly.
const TWO_POW_510: f64 = f64::from_bits((1023 + 510) << 52);

/// 2^600, exactly.
const TWO_POW_600: f64 = f64::from_bits((1023 + 600) << 52);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::QuantityExpr;
    use crate::quantities::{ApparentPower, ReactivePower};

    #[test]
    fn quantities_of_the_power_markers() {
        assert_eq!(VoltAmpere::QUANTITY, QuantityExpr::of::<ApparentPower>());
        assert_eq!(Var::QUANTITY, QuantityExpr::of::<ReactivePower>());
        assert_eq!(Watt::QUANTITY, QuantityExpr::Derived(Watt::DIM));
        assert_eq!(VoltAmpere::DIM, Watt::DIM);
        assert_eq!(Var::DIM, Watt::DIM);
        assert_eq!(
            VoltAmpere::QUANTITY.const_converts(Var::QUANTITY),
            Some(false)
        );
        assert_eq!(
            VoltAmpere::QUANTITY.const_converts(Watt::QUANTITY),
            Some(false)
        );
        assert_eq!(
            Watt::QUANTITY.const_converts(VoltAmpere::QUANTITY),
            Some(false)
        );
    }

    #[test]
    fn apparent_power_of_a_resistive_load() {
        // a real current in phase with the voltage: all of it active, none reactive
        let v = Complex::<Volt, One, f64>::bounded(230.0, 0.0);
        let i = Complex::<Ampere, One, f64>::bounded(2.0, 0.0);
        let s = v.apparent_power(i);
        assert_eq!(s.get(), (460.0, 0.0));
        assert_eq!(s.active().get(), 460.0);
        assert_eq!(s.reactive().get(), 0.0);
        assert_eq!(s.apparent().unwrap().get(), 460.0);
        assert_eq!(s.power_factor().unwrap().get(), 1.0);
    }

    /// `|S|²` past the float's range or below it, and `|S|` itself past it.
    #[test]
    fn apparent_power_at_the_ends_of_a_float() {
        let f32s = |re, im| {
            let s = Complex::<VoltAmpere, One, f32>::bounded(re, im);
            s.apparent().map(Fixed::get)
        };
        let f64s = |re, im| {
            let s = Complex::<VoltAmpere, One, f64>::bounded(re, im);
            s.apparent().map(Fixed::get)
        };
        assert_eq!(f32s(3e30, 4e30), Some(5e30));
        assert_eq!(f32s(3e-30, 4e-30), Some(5e-30));
        assert_eq!(f32s(3e38, 3e38), None);
        let x = 2f64.powi(700);
        assert_eq!(f64s(3.0 * x, 4.0 * x), Some(5.0 * x));
        assert_eq!(f64s(3.0 / x, 4.0 / x), Some(5.0 / x));
        assert_eq!(f64s(f64::MAX, f64::MAX), None);
        assert_eq!(f64s(f64::INFINITY, 1.0), Some(f64::INFINITY));
    }

    #[test]
    fn apparent_power_of_a_3_4_5_triangle() {
        // S = 3 + 4j VA: active 3 W, reactive 4 var, apparent 5 VA, power factor 3/5
        let s = Complex::<VoltAmpere, One, i32>::new(3, 4);
        assert_eq!(s.active().get(), 3);
        assert_eq!(s.reactive().get(), 4);
        assert_eq!(s.apparent().unwrap().get(), 5);
        assert_eq!(s.power_factor().unwrap().get(), 0.6);
    }

    #[test]
    fn apparent_overflows_where_the_root_does_not_fit() {
        let s = Complex::<VoltAmpere, One, i8>::new(i8::MAX, i8::MAX);
        assert_eq!(s.apparent(), None);
    }

    #[test]
    fn apparent_refuses_a_root_only_f64_finds_whole() {
        // 2⁶⁰ + 1 rounds to 2⁶⁰ in f64, whose root is whole
        let s = |re, im| Complex::<VoltAmpere, One, i32>::new(re, im).apparent();
        assert_eq!(s(1 << 30, 1), None);
        assert_eq!(s(i32::MIN, 1), None);
        assert_eq!(s(i32::MIN, 0), None); // 2³¹ is whole, but no i32
        assert_eq!(s(-i32::MAX, 0).map(Fixed::get), Some(i32::MAX));
        assert_eq!(s(3 << 28, -4 << 28).map(Fixed::get), Some(5 << 28));
    }

    #[test]
    fn purely_reactive_load() {
        // a current 90° behind the voltage: all of it reactive, none active
        let v = Complex::<Volt, One, f64>::bounded(230.0, 0.0);
        let i = Complex::<Ampere, One, f64>::bounded(0.0, -2.0);
        let s = v.apparent_power(i);
        assert_eq!(s.active().get(), 0.0);
        assert_eq!(s.reactive().get(), 460.0);
        assert_eq!(s.power_factor().unwrap().get(), 0.0);
    }

    #[test]
    fn power_factor_of_no_power_is_undefined() {
        assert_eq!(
            Complex::<VoltAmpere, One, i16>::new(0, 0).power_factor(),
            Err(Undefined::NoApparentPower)
        );
        let zero = Complex::<VoltAmpere, One, f32>::bounded(-0.0, 0.0);
        assert_eq!(zero.power_factor(), Err(Undefined::NoApparentPower));
        // the smallest power there is still has a power factor
        let tiny = Complex::<VoltAmpere, One, f64>::bounded(0.0, 5e-324);
        assert_eq!(tiny.power_factor().unwrap().get(), 0.0);
        let tiny = Complex::<VoltAmpere, One, f64>::bounded(-5e-324, 0.0);
        assert_eq!(tiny.power_factor().unwrap().get(), -1.0);
    }

    #[test]
    fn power_factor_of_infinite_power() {
        let s = |p: f64, q: f64| Complex::<VoltAmpere, One, f64>::bounded(p, q).power_factor();
        let inf = f64::INFINITY;
        assert_eq!(s(inf, 1e300).unwrap().get(), 1.0);
        assert_eq!(s(-inf, 0.0).unwrap().get(), -1.0);
        assert_eq!(s(1.0, -inf).unwrap().get(), 0.0);
        assert_eq!(s(inf, inf), Err(Undefined::InfinitePower));
        assert_eq!(s(-inf, -inf), Err(Undefined::InfinitePower));
    }

    #[test]
    fn power_factor_where_the_square_overflows() {
        // 3 + 4j at every size is λ = 3/5, where |S|² passes the float's range (f32's too, before the f64 widening)
        for k in [1e300, f64::MAX / 5.0, 1e-300, 1e-320] {
            let s = Complex::<VoltAmpere, One, f64>::bounded(3.0 * k, 4.0 * k);
            assert!((s.power_factor().unwrap().get() - 0.6).abs() < 1e-12, "{k}");
        }
        for k in [1e37f32, f32::MAX / 5.0, 1e-44] {
            let s = Complex::<VoltAmpere, One, f32>::bounded(3.0 * k, 4.0 * k);
            assert!((s.power_factor().unwrap().get() - 0.6).abs() < 0.1, "{k}");
        }
        let s = Complex::<VoltAmpere, One, f32>::bounded(3e30, 4e30);
        assert!((s.power_factor().unwrap().get() - 0.6).abs() < 1e-7);
    }
}
