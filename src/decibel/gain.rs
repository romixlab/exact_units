//! A level into a gain of an integer storage, exactly or not at all: a gain is `10^k` for a whole number `k` of
//! decades and `2^k` for one of octaves, and irrational for every other level but 0.

use crate::fixed::{Factor, convert_exact};
use crate::{LevelForm, Magnitude, Repr, Storage};

/// What a level counts, for the levels whose gain is a whole number or a fraction.
#[derive(Copy, Clone)]
enum Base {
    /// Decades, the gain `10^k`.
    Ten,
    /// Octaves, the gain `2^k`.
    Two,
    /// Neither: `e^x` of a fraction `x` is irrational but at 0.
    E,
}

/// How many decades or octaves of gain one unit of a level is.
#[derive(Copy, Clone)]
pub(crate) struct Count {
    base: Base,
    per: Factor,
}

impl Count {
    /// For a level of `step` nepers a unit and a gain of `form`.
    pub(crate) const fn of(step: Magnitude, form: LevelForm) -> Self {
        // ln of the gain: its nepers for a root-power ratio, twice them for a power one
        let ln = match form {
            LevelForm::RootPower => step,
            LevelForm::Power => step.mul(Magnitude::ratio(2, 1)),
        };
        let (decades, octaves) = (ln.div(Magnitude::LN10), ln.div(Magnitude::LN2));
        let (base, per) = if decades.is_rational() {
            (Base::Ten, decades)
        } else if octaves.is_rational() {
            (Base::Two, octaves)
        } else {
            (Base::E, Magnitude::ONE)
        };
        Count {
            base,
            per: Factor::of(per),
        }
    }

    /// For a level in dB.
    pub(crate) const fn db(form: LevelForm) -> Self {
        Self::of(Magnitude::LN10.div(Magnitude::ratio(20, 1)), form)
    }

    /// For a level in Np.
    pub(crate) const fn np(form: LevelForm) -> Self {
        Self::of(Magnitude::ONE, form)
    }

    /// The gain at the level `v` (at `-v` where `loss`) over `scale`, where it is a whole number that fits `T`.
    pub(crate) fn gain<T: Storage>(self, v: Repr, loss: bool, scale: Magnitude) -> Option<T> {
        let (n, d) = scale.to_ratio()?;
        let zero = match v {
            Repr::Int(i) => i == 0,
            Repr::Float(x) => x == 0.0,
        };
        let (base, k) = match self.base {
            _ if zero => (10, 0),
            Base::E => return None,
            Base::Ten => (10, convert_exact::<i64>(v, self.per)?),
            Base::Two => (2, convert_exact::<i64>(v, self.per)?),
        };
        // the gain over scale is top / bottom, in lowest terms throughout
        let (mut top, mut bottom) = (d, n);
        let up = (k > 0) != loss;
        for _ in 0..k.unsigned_abs() {
            if up {
                (top, bottom) = times(top, bottom, base)?;
            } else {
                (bottom, top) = times(bottom, top, base)?;
            }
        }
        if bottom != 1 {
            return None;
        }
        T::from_int(i128::try_from(top).ok()?)
    }
}

/// `a · base / b` in lowest terms, as `a / b` is; `None` past `u128`, which ends a walk of 128 steps or so: `b` runs
/// out of factors of `base` and `a` grows.
#[expect(
    clippy::arithmetic_side_effects,
    clippy::integer_division,
    reason = "g is a divisor of base, 2 or 10, and of b: never 0, and both divide evenly"
)]
fn times(a: u128, b: u128, base: u128) -> Option<(u128, u128)> {
    let g = crate::point::gcd(b, base);
    Some((a.checked_mul(base / g)?, b / g))
}
