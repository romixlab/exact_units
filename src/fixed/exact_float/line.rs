//! A point into another origin and steps, worked exactly for a float on either side: `(x · num · 2^shift + add) / den`
//! ([Line]), and that reduced into the period of a modulo origin ([Turn]), then rounded once.

use super::{Binary, Factor, Quotient, Rounded, Wide, bits, mul_wide, not_finite, shl, shr};
use crate::fixed::rounding::{Overflow, Rounding};
use crate::fixed::storage::{Repr, Storage};
use crate::interval::Num;
use crate::point::gcd;
use crate::{Magnitude, Offset};

/// `y = (x · num · 2^shift + add) / den`, every part below 2¹²⁷: `shift` 0 for a factor that is a fraction of
/// integers, else the factor's 64-bit fixed point.
#[derive(Copy, Clone, Debug)]
pub(crate) struct Line {
    pub(crate) num: i128,
    pub(crate) add: i128,
    pub(crate) den: i128,
    shift: i32,
}

#[expect(
    clippy::as_conversions,
    clippy::cast_possible_wrap,
    reason = "const fn: From is not const on stable; p is checked to be at most i128::MAX"
)]
const fn product(a: u128, b: u128) -> Option<i128> {
    match a.checked_mul(b) {
        Some(p) if p <= i128::MAX as u128 => Some(p as i128),
        _ => None,
    }
}

impl Line {
    /// `y = x · factor + offset`.
    #[expect(
        clippy::panic,
        reason = "a compile error in const code, as documented: a conversion between points that does not fit its \
                  widened arithmetic"
    )]
    #[expect(
        clippy::as_conversions,
        clippy::cast_possible_wrap,
        clippy::arithmetic_side_effects,
        reason = "const fn: From is not const on stable; g divides den, which is in 1..=i128::MAX, so g is too"
    )]
    pub(crate) const fn of(factor: Magnitude, offset: Offset) -> Line {
        let f = Factor::of(factor);
        let Some((bn, bd)) = offset.to_ratio() else {
            panic!("the offset between these origins is not a fraction of integers")
        };
        let (Some(num), Some(add), Some(den)) = (
            product(f.num, bd),
            product(bn.unsigned_abs(), f.den),
            product(f.den, bd),
        ) else {
            panic!("the factor and offset between these origins don't fit 128 bits")
        };
        let g = gcd(
            gcd(num.unsigned_abs(), add.unsigned_abs()),
            den.unsigned_abs(),
        ) as i128;
        let add = add / g;
        Line {
            num: num / g,
            add: if bn < 0 { -add } else { add },
            den: den / g,
            shift: f.shift,
        }
    }

    /// `x · num · 2^shift` and `add`, both over `den`.
    #[expect(
        clippy::arithmetic_side_effects,
        reason = "the exponents are within ±1100 and a shift of 32 bits: far inside i64"
    )]
    fn parts(self, x: Binary) -> (Wide, Wide) {
        // a storage has at most 64 bits: the product has at most 191
        let product = mul_wide(x.m, self.num.unsigned_abs());
        (
            Wide::new(x.neg, product, x.e + i64::from(self.shift)),
            Wide::new(self.add < 0, (0, self.add.unsigned_abs()), 0),
        )
    }

    /// `y` over `den`; −0 stays −0 where nothing is added.
    fn over_den(self, x: Binary) -> Wide {
        let (p, c) = self.parts(x);
        if self.add == 0 { p } else { p.plus(c) }
    }

    /// `y` in `T2`: exactly, else `None`, for `r` `None`; else rounded once by `r`, `None` past `T2`. ±∞ stays in a
    /// float `T2`.
    pub(crate) fn apply<T2: Storage>(self, x: Repr, r: Option<Rounding>) -> Option<T2> {
        match Binary::of(x) {
            Some(b) => Quotient::ratio(self.over_den(b), self.den.unsigned_abs())
                .settle(r, Overflow::Checked),
            None => not_finite(x, r, Overflow::Checked),
        }
    }
}

/// A [Line] into a modulo origin: `y` reduced into the period, `span · 2^shift / line.den`.
#[derive(Copy, Clone, Debug)]
pub(crate) struct Turn {
    line: Line,
    /// Below 2¹²⁷.
    span: u128,
    /// 0, or negative for a period that isn't a fraction of integers.
    shift: i32,
    /// The period's whole number of steps, 0 where it isn't one.
    steps: i128,
    /// Whether the period is a fraction of integers; else `span` is its top 127 bits.
    exact: bool,
}

impl Turn {
    /// `line` reduced by the period `m`, in the steps of its result.
    #[expect(
        clippy::panic,
        reason = "a compile error in const code, as documented: a period that does not fit the widened arithmetic"
    )]
    #[expect(
        clippy::as_conversions,
        clippy::cast_possible_truncation,
        clippy::cast_possible_wrap,
        clippy::arithmetic_side_effects,
        reason = "const fn: From is not const on stable; g divides den, which is in 1..=i128::MAX, so g is too; the \
                  exponent of a period is within ±2000; a mantissa's top 127 bits fit i128"
    )]
    pub(crate) const fn of(line: Line, m: Magnitude) -> Turn {
        if let Some((mn, md)) = m.to_ratio() {
            let (Some(num), Some(add), Some(den), Some(span)) = (
                product(line.num.unsigned_abs(), md),
                product(line.add.unsigned_abs(), md),
                product(line.den.unsigned_abs(), md),
                product(mn, line.den.unsigned_abs()),
            ) else {
                panic!("the factor between these origins and the period don't fit 128 bits")
            };
            return Turn {
                line: Line {
                    num,
                    add: if line.add < 0 { -add } else { add },
                    den,
                    shift: line.shift,
                },
                span: span.unsigned_abs(),
                shift: 0,
                steps: if md == 1 && mn <= i128::MAX as u128 {
                    mn as i128
                } else {
                    0
                },
                exact: true,
            };
        }
        let Some(m) = m.bounds() else {
            crate::MagnitudeError::Measured.panic()
        };
        let p = m.lo.mul(Num::of(line.den.unsigned_abs()), false);
        let shift = p.e + 1;
        // the offset is below 2⁶⁴ periods, as a point that is reduced is
        let add_bits = 128 - line.add.unsigned_abs().leading_zeros() as i64;
        assert!(
            shift <= 0,
            "the period of this origin doesn't fit the widened arithmetic (128 bits)"
        );
        assert!(
            add_bits <= shift + 127 + 64,
            "the offset between these origins doesn't fit the widened arithmetic (128 bits)"
        );
        Turn {
            line,
            span: p.m >> 1,
            shift: shift as i32,
            steps: 0,
            exact: false,
        }
    }

    /// `y` reduced into the period in `T2`: exactly, else `None`, for `r` `None`; else rounded once by `r`, a result
    /// that rounds up to the period's end back at its start. A signed integer `T2` counts from `-m/2`, any other
    /// storage from 0. `None` for NaN and ±∞, and where the period isn't a fraction of integers for a `y` outside it
    /// (exactly) or 2⁶⁴ periods away (rounded).
    pub(crate) fn apply<T2: Storage>(self, x: Repr, r: Option<Rounding>) -> Option<T2> {
        let x = Binary::of(x)?;
        let den = self.line.den.unsigned_abs();
        let y = self.line.over_den(x);
        let signed = T2::MIN_INT < 0;
        let inside = y.n == (0, 0) || (!y.neg && y.below(self.span, i64::from(self.shift)));
        let y = if inside && !signed {
            Wide { neg: false, ..y }
        } else if r.is_none() && !self.exact {
            return None;
        } else {
            self.reduce(x, signed)?
        };
        let q = Quotient::ratio(y, den);
        if !T2::IS_FLOAT {
            return match q.to_int(r.unwrap_or(Rounding::Truncate)) {
                (Rounded::Value(_), false) if r.is_none() => None,
                (Rounded::Value(v), _) => {
                    T2::from_int(crate::point::canonical::<T2, i128>(v, self.steps))
                }
                (Rounded::Past, _) => None,
            };
        }
        let y: T2 = q.settle(r, Overflow::Checked)?;
        let b = Binary::of(y.to_repr())?;
        if Wide::new(false, mul_wide(b.m, den), b.e).below(self.span, i64::from(self.shift)) {
            Some(y)
        } else {
            Some(T2::ZERO)
        }
    }

    /// `y` over `den` in `[0, m)`, or in `[-m/2, m - m/2)` for a `signed` result (whole steps `m`).
    #[expect(
        clippy::arithmetic_side_effects,
        reason = "residues are below the period, which is below 2¹²⁷, so sums of two fit and a residue is subtracted \
                  from no less; exponents are far inside i64; steps - steps / 2 is at most the period over den"
    )]
    fn reduce(self, x: Binary, signed: bool) -> Option<Wide> {
        let m = self.span;
        let t = i64::from(self.shift);
        let (p, c) = self.line.parts(x);
        let k = p.e - t;
        if !self.exact && i64::from(bits(p.n)) + k > 127 + 64 {
            return None;
        }
        let of = |w: Wide| {
            let v = residue(w.n, w.e - t, m);
            if w.neg && v != 0 { m - v } else { v }
        };
        let sum = of(p) + of(c);
        let mut base = if sum >= m { sum - m } else { sum };
        // what is left of p below the period's last place, on p's side of base
        let rest = low(p.n, k);
        let down = rest != (0, 0) && p.neg;
        if down && base == 0 {
            base = m;
        }
        let mut neg = false;
        if signed {
            let half = (self.steps - self.steps / 2).unsigned_abs() * self.line.den.unsigned_abs();
            if base > half || (base == half && !down) {
                (neg, base) = (true, m - base);
            }
        }
        let base = Wide::new(neg, (0, base), t);
        Some(if rest == (0, 0) {
            base
        } else {
            base.plus(Wide::new(p.neg, rest, p.e))
        })
    }
}

impl Wide {
    /// `|self| < p · 2^t`, for `p` below 2¹²⁸.
    #[expect(
        clippy::arithmetic_side_effects,
        reason = "exponents are far inside i64 and bit lengths at most 256"
    )]
    fn below(self, p: u128, t: i64) -> bool {
        if self.n == (0, 0) {
            return p != 0;
        }
        let k = self.e - t;
        // the whole part of |self| · 2^-t against p: what is cut off is below 1
        let whole = match (u32::try_from(k), u32::try_from(-k)) {
            (Ok(up), _) if i64::from(bits(self.n)) + k <= 128 => shl(self.n, up),
            (Ok(_), _) => return false,
            (Err(_), Ok(down)) if down < 256 => shr(self.n, down).0,
            (Err(_), _) => (0, 0),
        };
        whole.0 == 0 && whole.1 < p
    }
}

/// The whole part of `n · 2^k` modulo `m`, `0 < m < 2¹²⁷`: a bit at a time.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "r < m < 2¹²⁷, so 2r + 1 fits; i is above skip, so i - 1 is a bit of n"
)]
fn residue(n: (u128, u128), k: i64, m: u128) -> u128 {
    let (skip, more) = match u32::try_from(k) {
        Ok(up) => (0, up),
        Err(_) => (u32::try_from(-k).unwrap_or(u32::MAX), 0),
    };
    let mut r = 0u128;
    let mut push = |bit: u128| {
        r = r * 2 + bit;
        if r >= m {
            r -= m;
        }
    };
    let mut i = bits(n);
    while i > skip {
        i -= 1;
        push(if i >= 128 {
            (n.0 >> (i - 128)) & 1
        } else {
            (n.1 >> i) & 1
        });
    }
    for _ in 0..more {
        push(0);
    }
    r
}

/// The bits of `n · 2^k` below 1, as they stand in `n`.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "the shifts are below 128, the cases split at 128 and 256"
)]
const fn low(n: (u128, u128), k: i64) -> (u128, u128) {
    match k.unsigned_abs() {
        _ if k >= 0 => (0, 0),
        s @ 0..128 => (0, n.1 & ((1 << s) - 1)),
        s @ 128..256 => (n.0 & ((1 << (s - 128)) - 1), n.1),
        _ => n,
    }
}
