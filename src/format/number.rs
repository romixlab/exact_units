//! A number in the unit itself, as `{:#}` writes it: exact decimal digits where the steps are a fraction of integers
//! and the decimal ends, a float's shortest digits with the point moved by a power of ten, else a float's digits after
//! `≈`. A precision rounds to the nearest (a tie to even, as Rust's float formatting does). Width, fill, alignment, `+`
//! and `0` go around the whole field.

use super::{FIGURE_SPACE, Minus, Pad};
use crate::Magnitude;
use crate::fixed::storage::Repr;
use crate::fixed::{Factor, convert_exact};
use crate::point::gcd;
use crate::text::{Buf, Decimal};
use core::fmt::{self, Write as _};

/// The mark of a number whose digits are not all of it.
pub(crate) const APPROX: &str = "≈";

/// A number to write in decimal.
#[derive(Copy, Clone)]
pub(crate) enum Number {
    /// `m / d` exactly.
    Ratio { neg: bool, m: u128, d: u128 },
    /// A float times a power of ten: the float's shortest digits `m · 10^e`, and the product rounded to a float.
    Digits {
        neg: bool,
        m: u128,
        e: i32,
        near: f64,
    },
    /// A float that is the number itself, or ±∞, or NaN where the number has no value.
    Float(f64),
    /// A float near the number.
    Near(f64),
}

impl Number {
    /// `v` steps of `scale`: exact when the scale is a fraction of integers and the product fits, or when a float `v`
    /// has an exact product or a scale that only moves its point. The storage is known where this is inlined, so
    /// firmware that prints integers alone links nothing of the floats.
    #[inline(always)]
    pub(crate) fn of(v: Repr, scale: Magnitude) -> Number {
        match v {
            Repr::Int(x) => Self::of_int(x, scale),
            Repr::Float(x) => Self::of_float(x, scale),
        }
    }

    /// [of](Self::of) an integer: one copy for all quantities.
    #[inline(never)]
    #[expect(
        clippy::as_conversions,
        clippy::cast_precision_loss,
        reason = "no exact form (not a fraction of integers, or past u128): written as a float near it, marked"
    )]
    fn of_int(x: i128, scale: Magnitude) -> Number {
        if x == 0 {
            return Number::Float(0.0);
        }
        scale
            .to_ratio()
            .and_then(|(num, den)| {
                Some(Self::ratio(x < 0, x.unsigned_abs().checked_mul(num)?, den))
            })
            .unwrap_or_else(|| Self::near(x as f64, scale))
    }

    /// [of](Self::of) a float: one copy for all quantities.
    #[inline(never)]
    fn of_float(x: f64, scale: Magnitude) -> Number {
        if !x.is_finite() || x == 0.0 {
            return Number::Float(x);
        }
        Self::shifted(x, scale)
            .or_else(|| {
                let (num, den) = scale.to_ratio()?;
                let f = Factor { num, den, shift: 0 };
                convert_exact(Repr::Float(x), f).map(Number::Float)
            })
            .unwrap_or_else(|| Self::near(x, scale))
    }

    /// A float near `x · scale`; NaN for a scale with μ₀, G or m_u left in it: no value without a named set.
    fn near(x: f64, scale: Magnitude) -> Number {
        match scale.apply_f64(x) {
            Some(y) => Number::Near(y),
            None => Number::Float(f64::NAN),
        }
    }

    /// `x`, finite and not 0, times a `scale` that is a power of ten: its shortest digits, the point moved.
    fn shifted(x: f64, scale: Magnitude) -> Option<Number> {
        let shift = i32::from(scale.as_pow10()?);
        if shift == 0 {
            return Some(Number::Float(x));
        }
        let mut buf = Buf::new();
        write!(buf, "{x:e}").ok()?;
        let (Decimal { neg, m, e }, _) = Decimal::parse(buf.as_str())?;
        Some(Number::Digits {
            neg,
            m,
            e: e.checked_add(shift)?,
            near: scale.apply_f64(x)?,
        })
    }

    /// `±m / d`, `d > 0`; a float near it when `d` is too large to take a digit at a time.
    #[expect(
        clippy::as_conversions,
        clippy::cast_precision_loss,
        reason = "a d too large for the digits is shown as a float near it, marked"
    )]
    pub(crate) fn ratio(neg: bool, m: u128, d: u128) -> Number {
        if d > u128::MAX / 10 {
            Number::Near(m as f64 / d as f64 * if neg { -1.0 } else { 1.0 })
        } else {
            Number::Ratio { neg, m, d }
        }
    }

    /// `≈` where the digits written without a precision are only near the number, else nothing. With a precision the
    /// caller names the rounding, so there is no mark.
    pub(crate) fn mark(self, prec: Option<usize>) -> &'static str {
        let near = match self {
            Number::Ratio { m, d, .. } => !ends(m, d),
            Number::Near(_) => true,
            Number::Digits { .. } | Number::Float(_) => false,
        };
        if near && prec.is_none() { APPROX } else { "" }
    }

    /// Below zero, `-0.0` included (it writes as `-0`); not NaN.
    pub(crate) fn is_negative(self) -> bool {
        match self {
            Number::Ratio { neg, m, .. } => neg && m != 0,
            Number::Digits { neg, .. } => neg,
            Number::Float(x) | Number::Near(x) => x.is_sign_negative() && !x.is_nan(),
        }
    }

    /// The digits without the sign: with `prec` that many after the point, rounded to the nearest, a tie to even;
    /// without, the exact form, or a float's shortest form where [mark](Self::mark) says so.
    #[expect(
        clippy::arithmetic_side_effects,
        reason = "d is in 1..=u128::MAX / 10 (Number::ratio) and r < d, so 10·r and 2·r fit; n and nines count digits, \
                  at most prec"
    )]
    pub(crate) fn write_abs(self, prec: Option<usize>, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (m, d) = match self {
            Number::Digits { m, e, near, .. } => {
                return match prec {
                    Some(p) if near.is_finite() => write!(f, "{:.*}", p, near.abs()),
                    // past the largest float the number is a whole one
                    Some(p) => {
                        write_digits(f, m, e)?;
                        write_zeros(f, ".", p)
                    }
                    None => write_digits(f, m, e),
                };
            }
            Number::Float(x) | Number::Near(x) => {
                return match prec {
                    Some(p) => write!(f, "{:.*}", p, x.abs()),
                    None => write!(f, "{}", x.abs()),
                };
            }
            Number::Ratio { m, d, .. } => (m, d),
        };
        let (int, mut r) = (m / d, m % d);
        let Some(prec) = prec else {
            if !ends(m, d) {
                #[expect(
                    clippy::as_conversions,
                    clippy::cast_precision_loss,
                    reason = "a decimal that doesn't end is shown as a float's shortest form, marked"
                )]
                return write!(f, "{}", m as f64 / d as f64);
            }
            write!(f, "{int}")?;
            if r != 0 {
                f.write_str(".")?;
            }
            while r != 0 {
                r *= 10;
                write!(f, "{}", r / d)?;
                r %= d;
            }
            return Ok(());
        };
        // Digits stream out one at a time: the last digit below 9 (or the integer part) and the 9s after it are held
        // back, as rounding up turns them into that digit + 1 and 0s.
        let mut held: Option<u8> = None; // None: the integer part
        let (mut nines, mut n) = (0usize, 0usize);
        while n < prec && r != 0 {
            r *= 10;
            // r was below d, so 10·r / d is a digit
            let Ok(digit) = u8::try_from(r / d) else {
                return Err(fmt::Error);
            };
            r %= d;
            n += 1;
            if digit == 9 {
                nines += 1;
                continue;
            }
            write_held(f, int, held, false)?;
            if held.is_none() {
                f.write_str(".")?;
            }
            for _ in 0..nines {
                f.write_str("9")?;
            }
            (held, nines) = (Some(digit), 0);
        }
        let odd = match (nines, held) {
            (0, Some(digit)) => digit % 2 == 1,
            (0, None) => int % 2 == 1,
            _ => true,
        };
        let up = r != 0 && (2 * r > d || (2 * r == d && odd));
        write_held(f, int, held, up)?;
        if held.is_none() && prec > 0 {
            f.write_str(".")?;
        }
        let tail = if up { "0" } else { "9" };
        for _ in 0..nines {
            f.write_str(tail)?;
        }
        for _ in n..prec {
            f.write_str("0")?;
        }
        Ok(())
    }
}

/// The integer part or a held digit; one more when rounded up.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "up needs a remainder, so d >= 2 and int + 1 fits; a held digit is 0 to 8 (9s wait as nines)"
)]
fn write_held(f: &mut fmt::Formatter<'_>, int: u128, held: Option<u8>, up: bool) -> fmt::Result {
    let up = u8::from(up);
    match held {
        None if up == 1 => write!(f, "{}", int + 1),
        None => write!(f, "{int}"),
        Some(digit) => write!(f, "{}", digit + up),
    }
}

/// `m · 10^e` in decimal digits, `m` without trailing zeros.
fn write_digits(f: &mut fmt::Formatter<'_>, m: u128, e: i32) -> fmt::Result {
    let places = usize::try_from(e.unsigned_abs()).map_err(|_| fmt::Error)?;
    if e >= 0 {
        write!(f, "{m}")?;
        return write_zeros(f, "", places);
    }
    let mut buf = Buf::new();
    write!(buf, "{m}")?;
    let digits = buf.as_str();
    if let Some(int) = digits.len().checked_sub(places).filter(|&n| n > 0) {
        let (int, frac) = digits.split_at_checked(int).ok_or(fmt::Error)?;
        return write!(f, "{int}.{frac}");
    }
    f.write_str("0.")?;
    write_zeros(f, "", places.saturating_sub(digits.len()))?;
    f.write_str(digits)
}

/// `lead` and `n` zeros, nothing for no zeros.
fn write_zeros(f: &mut fmt::Formatter<'_>, lead: &str, n: usize) -> fmt::Result {
    if n > 0 {
        f.write_str(lead)?;
    }
    for _ in 0..n {
        f.write_str("0")?;
    }
    Ok(())
}

/// Whether `m / d` is a finite decimal: no prime in `d`, in lowest terms, but 2 and 5. Its 128-bit divisions are
/// kilobytes on a Cortex-M, so it stays one copy.
#[inline(never)]
fn ends(m: u128, d: u128) -> bool {
    let mut d = d.checked_div(gcd(m, d)).unwrap_or(1);
    while d.is_multiple_of(2) {
        d /= 2;
    }
    while d.is_multiple_of(5) {
        d /= 5;
    }
    d == 1
}

/// Writes `body` after the sign (`-` when `neg`, `+` for the `+` flag) as one field: [pad_sign]. `mark`, [APPROX] or
/// nothing, goes before the sign.
pub(crate) fn pad(
    f: &mut fmt::Formatter<'_>,
    mark: &str,
    neg: bool,
    body: impl Fn(&mut fmt::Formatter<'_>) -> fmt::Result,
) -> fmt::Result {
    let sign = match (neg, f.sign_plus()) {
        (true, _) => "-",
        (false, true) => "+",
        (false, false) => "",
    };
    // both marks and signs are fixed, so their pairs are too
    let sign = match (mark.is_empty(), sign) {
        (true, s) => s,
        (false, "-") => "≈-",
        (false, "+") => "≈+",
        (false, _) => APPROX,
    };
    pad_sign(f, sign, body)
}

/// Writes `body` after `sign` as one field: the formatter's width filled around both by its fill and alignment
/// (right by default, as numbers are), or with the `0` flag zeros between the sign and the body. `body` gets a
/// formatter of its own, without the outer one's flags.
pub(crate) fn pad_sign(
    f: &mut fmt::Formatter<'_>,
    sign: &str,
    body: impl Fn(&mut fmt::Formatter<'_>) -> fmt::Result,
) -> fmt::Result {
    let body = Body(body);
    let Some(width) = f.width() else {
        f.write_str(sign)?;
        return write!(f, "{body}");
    };
    let mut count = Count(sign.chars().count());
    fmt::write(&mut count, format_args!("{body}"))?;
    let Some(fill) = width.checked_sub(count.0).filter(|&n| n > 0) else {
        f.write_str(sign)?;
        return write!(f, "{body}");
    };
    if f.sign_aware_zero_pad() {
        f.write_str(sign)?;
        for _ in 0..fill {
            f.write_str("0")?;
        }
        return write!(f, "{body}");
    }
    let (before, after) = match f.align() {
        Some(fmt::Alignment::Left) => (0, fill),
        #[expect(clippy::arithmetic_side_effects, reason = "fill / 2 is at most fill")]
        Some(fmt::Alignment::Center) => (fill / 2, fill - fill / 2),
        Some(fmt::Alignment::Right) | None => (fill, 0),
    };
    let c = f.fill();
    for _ in 0..before {
        write!(f, "{c}")?;
    }
    f.write_str(sign)?;
    write!(f, "{body}")?;
    for _ in 0..after {
        write!(f, "{c}")?;
    }
    Ok(())
}

/// How [write_signed] writes a number's sign and its integer digits.
pub(crate) struct Style {
    /// The minus of a negative number.
    pub(crate) minus: Minus,
    /// Integer digits and their padding, for a fixed width.
    pub(crate) width: Option<(u8, Pad)>,
    /// No sign where every digit is zero: `-0.0001` to two decimals is `0.00`.
    pub(crate) unsigned_zero: bool,
    /// The power of ten after the digits (`e−9`), 0 for none; none after a number whose digits are all zero.
    pub(crate) exp: i32,
}

/// A number with its sign, its power of ten, then its unit, as one field ([pad_sign]): `digits` are its digits
/// without the sign, the sign `style`'s minus where `neg`, `+` for the `+` flag. At a fixed width a slot for the sign and the integer digits
/// the width asks for come first, padded with figure spaces before the slot or zeros after it.
pub(crate) fn write_signed(
    f: &mut fmt::Formatter<'_>,
    neg: bool,
    style: &Style,
    digits: &impl fmt::Display,
    unit: &impl fmt::Display,
) -> fmt::Result {
    let mut scan = Scan {
        ints: 0,
        in_ints: true,
        nonzero: false,
    };
    fmt::write(&mut scan, format_args!("{digits}"))?;
    let neg = neg && (scan.nonzero || !style.unsigned_zero);
    let sign = match (neg, style.minus, f.sign_plus()) {
        (true, Minus::Hyphen, _) => "-",
        (true, Minus::Sign, _) => "\u{2212}",
        (false, _, true) => "+",
        (false, _, false) => "",
    };
    let exp = Exponent {
        exp: if scan.nonzero { style.exp } else { 0 },
        minus: style.minus,
    };
    let Some((ints, pad)) = style.width else {
        return pad_sign(f, sign, |f| write!(f, "{digits}{exp}{unit}"));
    };
    let missing = usize::from(ints).saturating_sub(scan.ints);
    let slot = if sign.is_empty() { "\u{2007}" } else { sign };
    pad_sign(f, "", |f| {
        if pad == Pad::FigureSpace {
            for _ in 0..missing {
                f.write_char(FIGURE_SPACE)?;
            }
        }
        f.write_str(slot)?;
        if pad == Pad::Zero {
            for _ in 0..missing {
                f.write_char('0')?;
            }
        }
        write!(f, "{digits}{exp}{unit}")
    })
}

/// A power of ten after a number's digits: `e−9` with [Minus::Sign], `e6`; nothing for 0.
#[derive(Copy, Clone, Debug)]
pub(crate) struct Exponent {
    pub(crate) exp: i32,
    pub(crate) minus: Minus,
}

impl fmt::Display for Exponent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match (self.exp, self.minus) {
            (0, _) => Ok(()),
            (e, Minus::Sign) if e < 0 => write!(f, "e\u{2212}{}", e.unsigned_abs()),
            (e, _) => write!(f, "e{e}"),
        }
    }
}

/// Reads a number's digits as they are written: how many come before the point, and whether one isn't zero.
struct Scan {
    ints: usize,
    in_ints: bool,
    nonzero: bool,
}

impl fmt::Write for Scan {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        for c in s.chars() {
            let digit = c.is_ascii_digit();
            self.in_ints &= digit;
            if self.in_ints {
                self.ints = self.ints.saturating_add(1);
            }
            self.nonzero |= digit && c != '0';
        }
        Ok(())
    }
}

struct Body<F>(F);

impl<F: Fn(&mut fmt::Formatter<'_>) -> fmt::Result> fmt::Display for Body<F> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        (self.0)(f)
    }
}

/// Counts characters, as the formatter's width does.
pub(crate) struct Count(pub(crate) usize);

impl fmt::Write for Count {
    #[expect(
        clippy::arithmetic_side_effects,
        reason = "the characters of one formatted number, far below usize::MAX"
    )]
    fn write_str(&mut self, s: &str) -> fmt::Result {
        self.0 += s.chars().count();
        Ok(())
    }
}
