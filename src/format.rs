//! Quantities written as text at run time. A value known only at run time (an `f64`, a [Fraction]) and a unit known
//! only at run time (a [UnitExpr](crate::UnitExpr) from [units::ALL](crate::units::ALL), a unit the
//! [Registry](crate::Registry) read, an [SIExpr](crate::SIExpr), any [Tree]) become text by the same prefix choice
//! and unit text as the typed [Exact](crate::Exact)'s `Display`.
//!
//! A [Format] says how: how many digits ([Digits]), which minus ([Minus]), one prefix for every value or one per
//! value, and a fixed width padded with figure spaces ([Pad]). [Format::value] writes one value; [Format::over] fixes
//! the prefix, the decimals and the width for a whole range, such as an axis or a column, from its ends.
//!
//! ```
//! # #[cfg(feature = "mechanical")] {
//! use exact_units::format::{Digits, Format};
//! use exact_units::units::{Area, Volume};
//! use exact_units::Unit;
//!
//! let f = Format::new().digits(Digits::significant(4));
//! assert_eq!(f.value(61.3e-6, &Volume::EXPR).to_string(), "61.30 cm³");
//! assert_eq!(f.value(740.1e-6, &Area::EXPR).to_string(), "740.1 mm²");
//! # }
//! ```

use crate::exact::decimal::{Expansion, write_fraction};
use crate::exact::{decade_of, value_in};
use crate::tree::{Tree, is_ratio, prefix_allowed, write_unit};
use crate::{Fraction, Prefix, Rounding};
use core::fmt::{self, Write as _};
use core::num::NonZeroU8;

pub(crate) mod choose;
pub(crate) mod number;

/// U+2007 FIGURE SPACE: a space as wide as a digit in a font whose digits have one width, which [Pad::FigureSpace]
/// fills with. `str::trim` removes it, so text padded with it reads back.
pub const FIGURE_SPACE: char = '\u{2007}';

/// U+2212 MINUS SIGN, which [Minus::Sign] writes. Text reads it as `-`.
pub const MINUS_SIGN: char = '\u{2212}';

/// How many digits a [Format] writes. A formatter's precision (`{:.3}`) is [Digits::Decimals] of it.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Digits {
    /// Every digit, so that the text reads back as the same value: an exact number's decimal, its repetend in
    /// brackets (`333.[3]`), else its fraction (`1000/7919`); a float's shortest decimal that reads back as that
    /// float.
    All,
    /// This many digits after the point, in the prefix written, rounded to the nearest and a tie to even.
    Decimals(u8),
    /// This many significant digits, rounded the same way: 4 writes `61.30 cm³` and `1.235 km`. A value that rounds
    /// up to the next power of ten keeps the count: 9.9996 is `10.00`.
    Significant(NonZeroU8),
}

impl Digits {
    /// [Digits::Significant] of `n`, and of 1 for 0.
    #[must_use]
    pub const fn significant(n: u8) -> Self {
        match NonZeroU8::new(n) {
            Some(n) => Digits::Significant(n),
            None => Digits::Significant(NonZeroU8::MIN),
        }
    }
}

/// The character a negative number starts with.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Default)]
pub enum Minus {
    /// `-`, the hyphen-minus of ASCII.
    #[default]
    Hyphen,
    /// `−`, U+2212 ([MINUS_SIGN]), the minus of typesetting: as wide as `+`, and in most fonts as a digit.
    Sign,
}

/// What fills the integer digits that a number of a fixed width doesn't use ([Format::width]).
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Default)]
pub enum Pad {
    /// Figure spaces ([FIGURE_SPACE]) before the sign: `  −5.00`.
    #[default]
    FigureSpace,
    /// Zeros after the sign: `−005.00`.
    Zero,
}

/// How a quantity is written: its digits, its minus, its prefix and its width. [Format::new] writes every digit, `-`,
/// the prefix that fits each value and the width each value needs; each method returns the format with one choice
/// changed.
///
/// The formatter's own options apply too: a precision is that many decimals, and the width, fill, alignment, `+` and
/// `0` apply to the whole field with its unit, as for [Fixed](crate::Fixed)'s `{:#}`.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Format {
    digits: Digits,
    minus: Minus,
    prefix: Option<Prefix>,
    width: Option<(u8, Pad)>,
    /// Any prefix the unit takes, in parentheses too (`m(m²)`), as a typed value's `in_prefix` writes it.
    any_prefix: bool,
}

impl Default for Format {
    fn default() -> Self {
        Self::new()
    }
}

impl Format {
    /// Every digit, `-`, the prefix chosen per value, the width each value needs.
    #[must_use]
    pub const fn new() -> Self {
        Format {
            digits: Digits::All,
            minus: Minus::Hyphen,
            prefix: None,
            width: None,
            any_prefix: false,
        }
    }

    /// With `digits`.
    #[must_use]
    pub const fn digits(self, digits: Digits) -> Self {
        Format { digits, ..self }
    }

    /// With `minus` before a negative number. A value that rounds to zero has no sign.
    #[must_use]
    pub const fn minus(self, minus: Minus) -> Self {
        Format { minus, ..self }
    }

    /// Every value in `prefix`, a scale on the whole unit as [write_unit] takes it: `Micro` on m² writes `mm²`. A
    /// prefix the unit doesn't take (`Milli` on `min`), or takes only in parentheses (`Milli` on m², which no
    /// prefix on the metre makes), writes the value in the unit itself, so that the text reads back.
    #[must_use]
    pub const fn prefix(self, prefix: Prefix) -> Self {
        Format {
            prefix: Some(prefix),
            ..self
        }
    }

    /// [prefix](Self::prefix), and a prefix that the unit takes only in parentheses written so: `5 m(m²)`, as a
    /// typed value's own text.
    pub(crate) const fn any_prefix(self, prefix: Prefix) -> Self {
        Format {
            prefix: Some(prefix),
            any_prefix: true,
            ..self
        }
    }

    /// At a fixed width: a slot for the sign (the minus, `+` with the `+` flag, else a figure space) and `ints`
    /// integer digits, those a value doesn't use filled by `pad`. Numbers in a column then keep their digits in
    /// place. A value with more integer digits takes the room it needs.
    #[must_use]
    pub const fn width(self, ints: u8, pad: Pad) -> Self {
        Format {
            width: Some((ints, pad)),
            ..self
        }
    }

    /// This format fixed for every value from `lo` to `hi` of `unit`, for an axis or a column. The prefix is chosen
    /// from the end of the larger magnitude (unless one is set), [Digits::Significant] becomes the decimals that end
    /// has, and a fixed width ([width](Self::width)) takes the integer digits of that end. Every value is then
    /// written alike.
    ///
    /// ```
    /// # #[cfg(feature = "mechanical")] {
    /// use exact_units::format::{Digits, FIGURE_SPACE, Format, Minus, Pad};
    /// use exact_units::{Unit, units::Area};
    ///
    /// let lane = Format::new()
    ///     .digits(Digits::significant(3))
    ///     .minus(Minus::Sign)
    ///     .width(0, Pad::FigureSpace)
    ///     .over(&Area::EXPR, -5e-4, 5e-4);
    /// let s = FIGURE_SPACE;
    /// assert_eq!(lane.value(4e-4, &Area::EXPR).to_string(), format!("{s}400 mm²"));
    /// assert_eq!(lane.value(-7.4e-5, &Area::EXPR).to_string(), format!("{s}−74 mm²"));
    /// # }
    /// ```
    #[must_use]
    pub fn over<'t, E: Tree<'t>>(
        self,
        unit: &E,
        lo: impl Into<Value>,
        hi: impl Into<Value>,
    ) -> Self {
        let decade = [lo.into(), hi.into()]
            .iter()
            .filter_map(|v| v.decade(self.digits))
            .max();
        let prefix = match self.prefix {
            Some(p) => self.fit(p, unit),
            None => choose::choose(unit, decade),
        };
        // the power of ten of the larger end's leading digit, in the prefix; a range of zeros as values near 1
        let lead = match (decade, prefix.pow10()) {
            (Some(e), Some(k)) => Some(e.saturating_sub(i32::from(k))),
            (None, _) => Some(0),
            (Some(_), None) => None,
        };
        let digits = match (self.digits, lead) {
            (Digits::Significant(s), Some(lead)) => {
                let d = i32::from(s.get())
                    .saturating_sub(1)
                    .saturating_sub(lead)
                    .max(0);
                Digits::Decimals(u8::try_from(d).unwrap_or(u8::MAX))
            }
            (d, _) => d,
        };
        let width = self.width.map(|(ints, pad)| {
            let ints = lead.map_or(ints, |lead| {
                u8::try_from(lead.saturating_add(1).max(1)).unwrap_or(u8::MAX)
            });
            (ints, pad)
        });
        Format {
            digits,
            prefix: Some(prefix),
            width,
            ..self
        }
    }

    /// The prefix [value](Self::value) writes `x` of `unit` in: the one set, where the unit takes it, else the one
    /// that puts the leading digit from 1 to 999 on the unit's first factor, its power taken, as
    /// [Exact::auto_prefix](crate::Exact::auto_prefix) chooses.
    #[must_use]
    pub fn prefix_for<'t, E: Tree<'t>>(&self, x: impl Into<Value>, unit: &E) -> Prefix {
        self.resolve(x.into(), self.digits, unit).0
    }

    /// `x` of `unit` written in this format: `61.30 cm³`.
    pub fn value<'u, 't, E: Tree<'t>>(self, x: impl Into<Value>, unit: &'u E) -> Formatted<'u, E> {
        Formatted {
            format: self,
            value: x.into(),
            unit,
        }
    }

    /// The unit as written after a number of this format, without the space before it: `mm²` in the prefix of
    /// [over](Self::over) or [prefix](Self::prefix), the unit alone where the prefix is chosen per value. For an axis
    /// title or a column head.
    pub fn unit<'u, 't, E: Tree<'t>>(self, unit: &'u E) -> UnitText<'u, E> {
        let prefix = self.prefix.map_or(Prefix::Unit, |p| self.fit(p, unit));
        UnitText { prefix, unit }
    }

    /// The prefix set, where `unit` takes it as this format writes prefixes, else none.
    fn fit<'t, E: Tree<'t>>(&self, p: Prefix, unit: &E) -> Prefix {
        let p = writable(p, unit);
        if self.any_prefix || choose::writes_bare(p, unit) {
            p
        } else {
            Prefix::Unit
        }
    }

    /// The prefix `x` is written in, the value to write in it and the power of ten that moves its point: the value
    /// itself and the prefix's power for a power of ten, the value divided by the prefix for another scale. The unit
    /// itself where the value has no form in the prefix.
    fn resolve<'t, E: Tree<'t>>(&self, x: Value, digits: Digits, unit: &E) -> (Prefix, Value, i32) {
        let prefix = match self.prefix {
            Some(p) => self.fit(p, unit),
            None => choose::choose(unit, x.decade(digits)),
        };
        if let Some(k) = prefix.pow10() {
            let shift = i32::from(k).saturating_neg();
            // every digit of an exact value: its decimal, else its fraction, in the prefix
            let fits = |v: Fraction| {
                Expansion::of(v.abs(), shift).is_some()
                    || v.checked_mul(Fraction::pow10(shift)).is_some()
            };
            return match x {
                Value::Exact(v) if digits == Digits::All && !fits(v) => (Prefix::Unit, x, 0),
                _ => (prefix, x, shift),
            };
        }
        let scaled = match x {
            Value::Float(v) => prefix.magnitude().map(|m| Value::Float(v / m.to_f64())),
            Value::Exact(v) => value_in(&v, prefix).map(Value::Exact),
        };
        match scaled {
            Some(v) => (prefix, v, 0),
            None => (Prefix::Unit, x, 0),
        }
    }
}

/// `p` where `unit` takes it so that the text reads back, else none: on a ratio only %, ‰, ppm and ppb.
pub(crate) fn writable<'t, E: Tree<'t>>(p: Prefix, unit: &E) -> Prefix {
    let ratio_prefix = matches!(
        p,
        Prefix::Unit | Prefix::Centi | Prefix::Milli | Prefix::Micro | Prefix::Nano
    );
    if (is_ratio(unit) && !ratio_prefix) || !prefix_allowed(p, unit) {
        Prefix::Unit
    } else {
        p
    }
}

/// A value to write: a float, or an exact fraction.
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Value {
    /// A float. NaN and the infinities are written by name: `NaN`, `inf`, `-inf`.
    Float(f64),
    /// An exact fraction, as an [Exact](crate::Exact) holds it.
    Exact(Fraction),
}

impl From<f64> for Value {
    fn from(x: f64) -> Self {
        Value::Float(x)
    }
}

impl From<f32> for Value {
    fn from(x: f32) -> Self {
        Value::Float(f64::from(x))
    }
}

impl From<Fraction> for Value {
    fn from(x: Fraction) -> Self {
        Value::Exact(x)
    }
}

impl From<i64> for Value {
    fn from(x: i64) -> Self {
        Value::Exact(Fraction::int(i128::from(x)))
    }
}

impl From<i32> for Value {
    fn from(x: i32) -> Self {
        Value::Exact(Fraction::int(i128::from(x)))
    }
}

impl From<u32> for Value {
    fn from(x: u32) -> Self {
        Value::Exact(Fraction::int(i128::from(x)))
    }
}

impl Value {
    /// Below zero; `-0.0` is not.
    fn is_negative(self) -> bool {
        match self {
            Value::Float(x) => x < 0.0,
            Value::Exact(x) => x.is_negative(),
        }
    }

    /// The power of ten of the leading digit as `digits` writes it (9.9996 to 4 digits is `10.00`, at 1); `None` for
    /// zero and for a float that isn't finite.
    fn decade(self, digits: Digits) -> Option<i32> {
        match self {
            Value::Float(x) => {
                if !x.is_finite() || x == 0.0 {
                    return None;
                }
                let precision = match digits {
                    Digits::Significant(s) => Some(usize::from(s.get()).saturating_sub(1)),
                    Digits::All | Digits::Decimals(_) => None,
                };
                Some(Sci::of(x, precision)?.exp())
            }
            Value::Exact(x) => {
                let e = decade_of(&x)?;
                let Digits::Significant(s) = digits else {
                    return Some(e);
                };
                // a value that rounds up to 10^(e+1)
                let d = i32::from(s.get()).saturating_sub(1).saturating_sub(e);
                let q = rounded(x, d)?;
                let top = 10u128.checked_pow(u32::from(s.get()))?;
                Some(if q.unsigned_abs() >= top {
                    e.saturating_add(1)
                } else {
                    e
                })
            }
        }
    }
}

/// `x · 10^d` rounded to the nearest integer, a tie to even; `None` past `i128`.
fn rounded(x: Fraction, d: i32) -> Option<i128> {
    x.checked_mul(Fraction::pow10(d))?
        .round(Rounding::NearestEven)
}

/// A value written in a [Format], from [Format::value].
#[derive(Copy, Clone, Debug)]
pub struct Formatted<'u, E> {
    format: Format,
    value: Value,
    unit: &'u E,
}

impl<'t, E: Tree<'t>> fmt::Display for Formatted<'_, E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let digits = match f.precision() {
            Some(p) => Digits::Decimals(u8::try_from(p).unwrap_or(u8::MAX)),
            None => self.format.digits,
        };
        let mut style = number::Style {
            minus: self.format.minus,
            width: self.format.width,
            unsigned_zero: true,
        };
        if let Value::Float(x) = self.value
            && !x.is_finite()
        {
            style.width = None;
            style.unsigned_zero = false;
            let name = if x.is_nan() { "NaN" } else { "inf" };
            let unit = UnitShown(Prefix::Unit, self.unit);
            return number::write_signed(f, x < 0.0, &style, &name, &unit);
        }
        let (prefix, x, shift) = self.format.resolve(self.value, digits, self.unit);
        let abs = Abs { x, shift, digits };
        let unit = UnitShown(prefix, self.unit);
        number::write_signed(f, x.is_negative(), &style, &abs, &unit)
    }
}

/// The unit after a number, with the space before it: [write_unit].
struct UnitShown<'u, E>(Prefix, &'u E);

impl<'t, E: Tree<'t>> fmt::Display for UnitShown<'_, E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_unit(self.0, self.1, f)
    }
}

/// A unit with a prefix as a number of a [Format] writes it, without the space before it, from [Format::unit].
#[derive(Copy, Clone, Debug)]
pub struct UnitText<'u, E> {
    prefix: Prefix,
    unit: &'u E,
}

impl<'t, E: Tree<'t>> fmt::Display for UnitText<'_, E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut out = NoLeadingSpace { f, first: true };
        write!(out, "{}", UnitShown(self.prefix, self.unit))
    }
}

/// Passes text on without its first character where that is a space.
struct NoLeadingSpace<'f, 'g> {
    f: &'f mut fmt::Formatter<'g>,
    first: bool,
}

impl fmt::Write for NoLeadingSpace<'_, '_> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let s = match (self.first, s.strip_prefix(' ')) {
            (true, Some(rest)) => rest,
            _ => s,
        };
        self.first &= s.is_empty();
        self.f.write_str(s)
    }
}

/// The digits of `|x · 10^shift|`, as `digits` says.
struct Abs {
    x: Value,
    shift: i32,
    digits: Digits,
}

impl fmt::Display for Abs {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let shift = self.shift;
        match (self.x, self.digits) {
            (Value::Float(v), Digits::All) => float_digits(f, v, shift, Digits::All),
            (Value::Exact(v), Digits::All) => {
                let v = v.abs();
                if let Some(e) = Expansion::of(v, shift) {
                    return write!(f, "{e}");
                }
                // Format::resolve writes the unit itself where the fraction doesn't fit the prefix
                let in_prefix = v.checked_mul(Fraction::pow10(shift)).ok_or(fmt::Error)?;
                write_fraction(in_prefix, f)
            }
            (Value::Exact(v), d) => match exact_digits(v, shift, d) {
                Some((q, d)) => integer_digits(f, q, d),
                None => float_digits(f, v.to_f64(), shift, d),
            },
            (Value::Float(v), d) => {
                match Fraction::from_f64(v).and_then(|v| exact_digits(v, shift, d)) {
                    Some((q, d)) => integer_digits(f, q, d),
                    None => float_digits(f, v, shift, d),
                }
            }
        }
    }
}

/// `|v · 10^shift|` rounded as `digits` says: the integer `q` and the decimals `d` it stands for, `q · 10^-d`.
fn exact_digits(v: Fraction, shift: i32, digits: Digits) -> Option<(u128, i32)> {
    let v = v.abs();
    let d = match digits {
        Digits::All => return None,
        Digits::Decimals(d) => i32::from(d),
        Digits::Significant(s) => {
            let last = i32::from(s.get()).saturating_sub(1);
            match Value::Exact(v).decade(digits) {
                Some(e) => last.saturating_sub(e.checked_add(shift)?),
                None => last,
            }
        }
    };
    let q = rounded(v, d.checked_add(shift)?)?;
    Some((q.unsigned_abs(), d))
}

/// `q · 10^-d` in decimal: `d` decimals where `d` is above zero, the zeros `-d` asks for after `q` where it is below.
pub(crate) fn integer_digits(f: &mut fmt::Formatter<'_>, q: u128, d: i32) -> fmt::Result {
    let s = Sci::int(q)?;
    let len = i32::try_from(s.digits().len()).map_err(|_| fmt::Error)?;
    let exp = len.saturating_sub(1).saturating_sub(d);
    positional(f, s.digits(), exp, d.max(0))
}

/// `|v| · 10^shift` from the float's own decimal digits: its shortest ones for [Digits::All], else rounded by Rust's
/// float formatting, which is exact on the float. Other digits are for a float no [Fraction] holds (below 2⁻¹⁰⁷, or
/// from 2¹⁸³ up), and digits past [SCI_DIGITS] are written as zeros.
fn float_digits(f: &mut fmt::Formatter<'_>, v: f64, shift: i32, digits: Digits) -> fmt::Result {
    let v = v.abs();
    let (precision, decimals) = match digits {
        Digits::All => (None, None),
        Digits::Significant(s) => (Some(usize::from(s.get()).saturating_sub(1)), None),
        Digits::Decimals(d) => {
            let d = i32::from(d);
            if v == 0.0 {
                return positional(f, &[], 0, d);
            }
            let shortest = Sci::of(v, None).ok_or(fmt::Error)?;
            // the significant digits down to 10^-d in the prefix
            let n = shortest.exp().saturating_add(shift).saturating_add(d);
            if n < 0 {
                // below one step: one step where the value is above half of it
                let first = shortest.digits().first().copied();
                let past_half = first.is_some_and(|c| c > b'5' || (c == b'5' && shortest.len > 1));
                return integer_digits(f, u128::from(n == -1 && past_half), d);
            }
            (Some(usize::try_from(n).map_err(|_| fmt::Error)?), Some(d))
        }
    };
    if v == 0.0 {
        let shown = precision.and_then(|p| i32::try_from(p).ok()).unwrap_or(0);
        return positional(f, &[], 0, shown);
    }
    let s = Sci::of(v, precision).ok_or(fmt::Error)?;
    let exp = s.exp().saturating_add(shift);
    let len = i32::try_from(s.digits().len()).map_err(|_| fmt::Error)?;
    let shown = match (decimals, precision) {
        (Some(d), _) => d,
        (None, Some(p)) => i32::try_from(p)
            .map_err(|_| fmt::Error)?
            .saturating_sub(exp)
            .max(0),
        (None, None) => len.saturating_sub(1).saturating_sub(exp).max(0),
    };
    positional(f, s.digits(), exp, shown)
}

/// Decimal digits `digits` (ASCII), the first at `10^exp`, written with `decimals` digits after the point: zeros
/// before and after where the digits don't reach. No digits is zero.
fn positional(f: &mut fmt::Formatter<'_>, digits: &[u8], exp: i32, decimals: i32) -> fmt::Result {
    let at = |p: i32| -> char {
        let i = exp.checked_sub(p).and_then(|i| usize::try_from(i).ok());
        i.and_then(|i| digits.get(i))
            .map_or('0', |&b| char::from(b))
    };
    if exp < 0 || digits.is_empty() {
        f.write_char('0')?;
    } else {
        for p in (0..=exp).rev() {
            f.write_char(at(p))?;
        }
    }
    if decimals > 0 {
        f.write_char('.')?;
        for p in 1..=decimals {
            f.write_char(at(p.saturating_neg()))?;
        }
    }
    Ok(())
}

/// The digits [Sci] keeps; a float's digits past them are written as zeros.
const SCI_DIGITS: usize = 48;

/// The digits and the power of ten of a number as `{:e}` writes it, read as it is written, without the text.
struct Sci {
    digits: [u8; SCI_DIGITS],
    len: usize,
    in_exp: bool,
    exp_neg: bool,
    exp: i32,
}

impl Sci {
    fn new() -> Sci {
        Sci {
            digits: [0; SCI_DIGITS],
            len: 0,
            in_exp: false,
            exp_neg: false,
            exp: 0,
        }
    }

    /// `|x|` in scientific notation: its shortest digits, or `precision` digits after the first.
    fn of(x: f64, precision: Option<usize>) -> Option<Sci> {
        let mut s = Sci::new();
        match precision {
            Some(p) => write!(s, "{:.*e}", p, x.abs()),
            None => write!(s, "{:e}", x.abs()),
        }
        .ok()?;
        Some(s)
    }

    /// The decimal digits of `q`, none for 0.
    fn int(q: u128) -> Result<Sci, fmt::Error> {
        let mut s = Sci::new();
        if q != 0 {
            write!(s, "{q}")?;
        }
        Ok(s)
    }

    fn digits(&self) -> &[u8] {
        self.digits.get(..self.len).unwrap_or_default()
    }

    /// The power of ten of the first digit.
    fn exp(&self) -> i32 {
        if self.exp_neg {
            self.exp.saturating_neg()
        } else {
            self.exp
        }
    }
}

impl fmt::Write for Sci {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        for c in s.chars() {
            match (c, c.to_digit(10)) {
                ('e' | 'E', _) => self.in_exp = true,
                ('-', _) if self.in_exp => self.exp_neg = true,
                (_, Some(d)) if self.in_exp => {
                    let d = i32::try_from(d).map_err(|_| fmt::Error)?;
                    self.exp = self
                        .exp
                        .checked_mul(10)
                        .and_then(|e| e.checked_add(d))
                        .ok_or(fmt::Error)?;
                }
                (_, Some(_)) => {
                    if let Some(slot) = self.digits.get_mut(self.len) {
                        *slot = u8::try_from(c).map_err(|_| fmt::Error)?;
                        self.len = self.len.saturating_add(1);
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }
}
