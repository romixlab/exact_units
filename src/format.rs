//! Quantities written as text at run time. A value known only at run time (an `f64`, a [Fraction]) and a unit known
//! only at run time (a [UnitExpr](crate::UnitExpr) from [units::ALL](crate::units::ALL), a unit the
//! [Registry](crate::Registry) read, an [SIExpr](crate::SIExpr), any [Tree]) become text by the same prefix choice
//! and unit text as the typed [Exact](crate::Exact)'s `Display`.
//!
//! A [Format] says how: how many digits ([Digits]), which minus ([Minus]), one prefix for every value or one per
//! value, and a fixed width padded with figure spaces ([Pad]). [Format::value] writes one value; [Format::over] fixes
//! the prefix, the decimals and the width for a whole range, such as an axis or a column, from its ends. A number that
//! changes in place, so that nothing beside it moves, is a [Field]'s, with a [Held] for what it remembers.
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
use crate::tree::{Node, Tree, is_ratio, prefix_allowed, write_unit};
use crate::{Dim, Fraction, Magnitude, Prefix, Rounding};
use core::fmt::{self, Write as _};
use core::num::NonZeroU8;

pub(crate) mod choose;
mod field;
pub(crate) mod number;

pub use field::{
    DASH, Decimals, Field, FieldNumber, FieldText, FieldUnit, Held, SignPlace, THIN_SPACE,
};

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
        Digits::Significant(one_at_least(n))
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
    /// The power of ten after the digits, fixed by [over](Self::over); `None` where the prefix is chosen per value,
    /// and the power with it, or set by hand, which writes none.
    exp: Option<i32>,
    width: Option<(u8, Pad)>,
    /// Any prefix the unit takes, in parentheses too (`m(m²)`), as a typed value's `in_prefix` writes it.
    any_prefix: bool,
    /// The unit and prefix a person reads best, [readable](Self::readable).
    readable: bool,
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
            exp: None,
            width: None,
            any_prefix: false,
            readable: false,
        }
    }

    /// With `digits`.
    #[must_use]
    pub const fn digits(self, digits: Digits) -> Self {
        Format { digits, ..self }
    }

    /// How many digits this format writes: the one set by [digits](Self::digits), [Digits::All] from
    /// [new](Self::new). [over](Self::over) turns [Digits::Significant] into [Digits::Decimals].
    ///
    /// ```
    /// use exact_units::format::{Digits, Format, NoUnit};
    ///
    /// let three = Format::new().digits(Digits::significant(3));
    /// assert_eq!(three.digit_choice(), Digits::significant(3));
    /// assert_eq!(three.over(&NoUnit, 0.0, 5.0).digit_choice(), Digits::Decimals(2));
    /// ```
    #[must_use]
    pub const fn digit_choice(&self) -> Digits {
        self.digits
    }

    /// The digits after the point that every value is written with, where that is one count for all: that of
    /// [Digits::Decimals], set or resolved by [over](Self::over) and [over_step](Self::over_step). `None` for
    /// [Digits::All] and [Digits::Significant], whose count depends on the value. A formatter's precision (`{:.3}`)
    /// still replaces it, and NaN and the infinities have no digits.
    ///
    /// ```
    /// use exact_units::format::{Digits, Format, NoUnit};
    ///
    /// let three = Format::new().digits(Digits::significant(3));
    /// assert_eq!(three.decimals(), None);
    /// assert_eq!(three.over(&NoUnit, 0.0, 5.0).decimals(), Some(2));
    /// assert_eq!(three.over_step(&NoUnit, 0.0, 5.0, 0.002).decimals(), Some(5));
    /// ```
    #[must_use]
    pub const fn decimals(&self) -> Option<u8> {
        match self.digits {
            Digits::Decimals(d) => Some(d),
            Digits::All | Digits::Significant(_) => None,
        }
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
            exp: None,
            ..self
        }
    }

    /// The one prefix every value is written in: the one set by [prefix](Self::prefix), or chosen by
    /// [over](Self::over) and [over_step](Self::over_step), where [Prefix::Unit] is none. `None` where the prefix is
    /// chosen per value. A prefix set by hand is returned as set, also for a unit that doesn't take it;
    /// [prefix_for](Self::prefix_for) gives the one written.
    ///
    /// ```
    /// use exact_units::Prefix;
    /// use exact_units::format::{Format, NoUnit};
    ///
    /// assert_eq!(Format::new().fixed_prefix(), None);
    /// assert_eq!(Format::new().prefix(Prefix::Milli).fixed_prefix(), Some(Prefix::Milli));
    /// assert_eq!(Format::new().over(&NoUnit, 0.0, 5e3).fixed_prefix(), Some(Prefix::Unit));
    /// ```
    #[must_use]
    pub const fn fixed_prefix(&self) -> Option<Prefix> {
        self.prefix
    }

    /// With the unit and prefix a person reads best where the prefix is chosen per value, for a setting or a status
    /// line rather than a column. Of the prefix [value](Self::value) chooses and the forms below, the one whose number
    /// writes in the fewest decimals, a repeating one never; on a tie, the larger unit, and of a decimal and a binary
    /// prefix, the decimal one.
    ///
    /// - A unit that takes binary prefixes (`B`, `bit`, `B/s`) also in kibi to tebi, where that puts the number from 1
    ///   to under 1024: 8589934592 B is `8 GiB`, not `8.589934592 GB`; 1500 B stays `1.5 kB`.
    /// - The second, from a minute up, also in `min`, `h` and `d`, and never in a prefix above the unit: 86400 s is
    ///   `1 d`, 600 s `10 min`, 90 s `90 s` (1.5 min has a decimal more), 1000 s `1000 s`, not `1 ks`.
    ///
    /// The text reads back: the [Registry](crate::Registry) reads every form. A prefix set by hand
    /// ([prefix](Self::prefix)) or fixed for a range ([over](Self::over)) is written as it is.
    ///
    /// ```
    /// # #[cfg(all(feature = "time", feature = "information"))] {
    /// use exact_units::format::Format;
    /// use exact_units::{Unit, units::{Byte, Second}};
    ///
    /// let f = Format::new().readable();
    /// assert_eq!(f.value(86_400, &Second::EXPR).to_string(), "1 d");
    /// assert_eq!(f.value(90, &Second::EXPR).to_string(), "90 s");
    /// assert_eq!(f.value(0.25, &Second::EXPR).to_string(), "250 ms");
    /// assert_eq!(f.value(8_589_934_592_i64, &Byte::EXPR).to_string(), "8 GiB");
    /// assert_eq!(f.value(1_500, &Byte::EXPR).to_string(), "1.5 kB");
    /// # }
    /// ```
    #[must_use]
    pub const fn readable(self) -> Self {
        Format {
            readable: true,
            ..self
        }
    }

    /// The form [readable](Self::readable) writes `x` of `unit` in, where it differs from the one
    /// [value](Self::value) chooses; `None` where it doesn't, or the format is not readable.
    fn readable_form<'t, E: Tree<'t>>(&self, x: Value, unit: &E) -> Option<Readable> {
        if !self.readable || self.prefix.is_some() {
            return None;
        }
        let exact = match x {
            Value::Exact(v) => v,
            Value::Float(v) => Fraction::from_f64(v.to_f64())?,
        };
        if exact.is_zero() {
            return None;
        }
        #[cfg(feature = "time")]
        if crate::tree::same(unit, &<crate::units::Second as crate::Unit>::EXPR) {
            return readable_time(exact);
        }
        let binary = self.fit(Prefix::Kibi, unit) == Prefix::Kibi;
        binary.then(|| readable_binary(exact, unit)).flatten()
    }

    /// [prefix](Self::prefix), and a prefix that the unit takes only in parentheses written so: `5 m(m²)`, as a
    /// typed value's own text.
    pub(crate) const fn any_prefix(self, prefix: Prefix) -> Self {
        Format {
            prefix: Some(prefix),
            exp: None,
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
    /// has, and a fixed width ([width](Self::width)) takes the integer digits of that end. Where that end needs a
    /// power of ten after its digits ([exponent_for](Self::exponent_for)), every value takes the same one. Every value
    /// is then written alike.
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
        self.fix(unit, [lo.into(), hi.into()], None)
    }

    /// [over](Self::over), with at least the decimals that [Digits::Significant] gives `step` in the prefix: the
    /// distance between neighbouring values, so that each reads apart from the next. With the span `hi - lo` as the
    /// step, every value of a narrow range far from zero reads apart: from 1000.1 to 1000.3 with 3 digits the ends
    /// alone give `1000` for each, the span `1000.100`. With the step between an axis's ticks and one digit, each tick
    /// reads apart from its neighbours. Other digits are those of [over](Self::over).
    ///
    /// ```
    /// use exact_units::format::{Digits, Format, NoUnit};
    ///
    /// let three = Format::new().digits(Digits::significant(3));
    /// assert_eq!(three.over(&NoUnit, 1000.1, 1000.3).value(1000.2344, &NoUnit).to_string(), "1000");
    /// let span = three.over_step(&NoUnit, 1000.1, 1000.3, 0.2);
    /// assert_eq!(span.value(1000.2344, &NoUnit).to_string(), "1000.234");
    /// ```
    #[must_use]
    pub fn over_step<'t, E: Tree<'t>>(
        self,
        unit: &E,
        lo: impl Into<Value>,
        hi: impl Into<Value>,
        step: impl Into<Value>,
    ) -> Self {
        self.fix(unit, [lo.into(), hi.into()], Some(step.into()))
    }

    /// [over](Self::over) and [over_step](Self::over_step).
    fn fix<'t, E: Tree<'t>>(self, unit: &E, ends: [Value; 2], step: Option<Value>) -> Self {
        let decade = ends.iter().filter_map(|v| v.decade(self.digits)).max();
        let prefix = match self.prefix {
            Some(p) => self.fit(p, unit),
            None => choose::choose(unit, decade),
        };
        let k = prefix.pow10().map(i32::from);
        // the power of ten of the larger end's leading digit, in the prefix; a range of zeros as values near 1
        let lead = match (decade, k) {
            (Some(e), Some(k)) => Some(e.saturating_sub(k)),
            (None, _) => Some(0),
            (Some(_), None) => None,
        };
        let exp = match (self.prefix, lead) {
            (None, Some(lead)) => exponent(lead),
            _ => 0,
        };
        // the same, after the power of ten the digits are written with
        let shown = |e: i32| k.map(|k| e.saturating_sub(k).saturating_sub(exp));
        let lead = lead.map(|lead| lead.saturating_sub(exp));
        let digits = match (self.digits, lead) {
            (Digits::Significant(s), Some(lead)) => {
                let decimals = |lead: i32| {
                    i32::from(s.get())
                        .saturating_sub(1)
                        .saturating_sub(lead)
                        .max(0)
                };
                let by_step = step
                    .and_then(|v| v.decade(Digits::All))
                    .and_then(shown)
                    .map_or(0, decimals);
                let d = decimals(lead).max(by_step);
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
            exp: Some(exp),
            width,
            ..self
        }
    }

    /// The prefix [value](Self::value) writes `x` of `unit` in: the one set, where the unit takes it, else the one
    /// that puts the leading digit from 1 to 999 on the unit's first factor, its power taken, as
    /// [Exact::auto_prefix](crate::Exact::auto_prefix) chooses.
    #[must_use]
    pub fn prefix_for<'t, E: Tree<'t>>(&self, x: impl Into<Value>, unit: &E) -> Prefix {
        self.resolve(x.into(), self.digits, unit).prefix
    }

    /// The power of ten [value](Self::value) writes after the digits of `x` of `unit`, 0 for none: −9 for `561e−9`.
    /// A number whose leading digit, in the prefix chosen, lies from 0.001 to under a million is written as it is;
    /// any other takes the power of ten by thousands that puts that digit from 1 to 999. A prefix set by hand
    /// ([prefix](Self::prefix)) writes none, and nor does a repeating decimal or a fraction, which would not read
    /// back with one.
    ///
    /// ```
    /// # #[cfg(feature = "angle")] {
    /// use exact_units::format::{Format, Minus, NoUnit};
    /// use exact_units::{Unit, units::Degree};
    ///
    /// let f = Format::new().minus(Minus::Sign);
    /// assert_eq!(f.exponent_for(5.61e-7, &NoUnit), -9);
    /// assert_eq!(f.value(5.61e-7, &NoUnit).to_string(), "561e−9");
    /// assert_eq!(f.value(1e-6, &Degree::EXPR).to_string(), "1e−6 °");
    /// assert_eq!(f.value(0.0125, &Degree::EXPR).to_string(), "0.0125 °");
    /// # }
    /// ```
    #[must_use]
    pub fn exponent_for<'t, E: Tree<'t>>(&self, x: impl Into<Value>, unit: &E) -> i32 {
        self.resolve(x.into(), self.digits, unit).exp
    }

    /// `x` of `unit` written in this format: `61.30 cm³`.
    pub fn value<'u, 't, E: Tree<'t>>(self, x: impl Into<Value>, unit: &'u E) -> Formatted<'u, E> {
        Formatted {
            format: self,
            value: x.into(),
            unit,
            with_unit: true,
        }
    }

    /// `x` of `unit` as [value](Self::value) writes it, without the unit: the number alone, in the prefix and with
    /// the digits and power of ten chosen for the unit. For an axis's tick labels or a column under a head that
    /// carries the unit ([unit](Self::unit)).
    ///
    /// ```
    /// # #[cfg(feature = "mechanical")] {
    /// use exact_units::format::{Digits, Format};
    /// use exact_units::{Unit, units::Area};
    ///
    /// let column = Format::new().digits(Digits::significant(3)).over(&Area::EXPR, 0.0, 5e-4);
    /// assert_eq!(column.unit(&Area::EXPR).to_string(), "mm²");
    /// assert_eq!(column.number(4e-4, &Area::EXPR).to_string(), "400");
    /// assert_eq!(column.number(7.4e-5, &Area::EXPR).to_string(), "74");
    /// # }
    /// ```
    pub fn number<'u, 't, E: Tree<'t>>(self, x: impl Into<Value>, unit: &'u E) -> Formatted<'u, E> {
        Formatted {
            format: self,
            value: x.into(),
            unit,
            with_unit: false,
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

    /// How `x` is written: its prefix, the value to write in it, the power of ten that moves its point and the one
    /// written after its digits. For a prefix of a power of ten the value itself, moved by the prefix's power and the
    /// one after the digits; for another scale the value divided by the prefix. The unit itself where the value has no
    /// form in the prefix.
    fn resolve<'t, E: Tree<'t>>(&self, x: Value, digits: Digits, unit: &E) -> Resolved {
        let decade = x.decade(digits);
        let prefix = match self.prefix {
            Some(p) => self.fit(p, unit),
            None => choose::choose(unit, decade),
        };
        let plain = |prefix, x| Resolved {
            prefix,
            x,
            shift: 0,
            exp: 0,
        };
        if let Some(k) = prefix.pow10() {
            let k = i32::from(k);
            let exp = match (self.prefix, self.exp, decade) {
                (_, Some(exp), _) => exp,
                (None, None, Some(e)) => exponent(e.saturating_sub(k)),
                _ => 0,
            };
            let at = |exp: i32| Resolved {
                prefix,
                x,
                shift: k.saturating_add(exp).saturating_neg(),
                exp,
            };
            let Value::Exact(v) = x else {
                return at(exp);
            };
            if digits != Digits::All {
                return at(exp);
            }
            // every digit of an exact value: a decimal that ends with a power of ten after it, else its decimal or
            // its fraction in the prefix, else in the unit itself
            let ends = |shift: i32| Expansion::of(v.abs(), shift).is_some_and(|e| e.ends());
            let fits = |shift: i32| {
                Expansion::of(v.abs(), shift).is_some()
                    || v.checked_mul(Fraction::pow10(shift)).is_some()
            };
            let with_exp = at(exp);
            if exp == 0 || ends(with_exp.shift) {
                return with_exp;
            }
            let without = at(0);
            return if fits(without.shift) {
                without
            } else {
                plain(Prefix::Unit, x)
            };
        }
        let scaled = match x {
            Value::Float(v) => v.in_prefix(prefix).map(Value::Float),
            Value::Exact(v) => value_in(&v, prefix).map(Value::Exact),
        };
        match scaled {
            Some(v) => plain(prefix, v),
            None => plain(Prefix::Unit, x),
        }
    }
}

/// A form [Format::readable] writes a value in.
#[derive(Copy, Clone)]
enum Readable {
    /// The unit given, in this prefix.
    Prefix(Prefix),
    /// Another unit of the same dimension and the value in it, without a prefix: `10 min`.
    #[cfg(feature = "time")]
    Unit(&'static crate::UnitExpr, Fraction),
}

/// The decimals `x` writes in, `None` for a repeating decimal or one past the room.
fn decimals(x: Fraction) -> Option<usize> {
    Expansion::of(x.abs(), 0)
        .filter(Expansion::ends)
        .map(|e| e.decimals())
}

/// The form of [Format::readable] for a whole number of a binary prefix: the binary prefix from 1 to under 1024 that
/// writes `x` in fewer decimals than the decimal prefix [choose::choose] picks.
fn readable_binary<'t, E: Tree<'t>>(x: Fraction, unit: &E) -> Option<Readable> {
    let decimal = choose::choose(unit, Value::Exact(x).decade(Digits::All));
    let fewest = value_in(&x, decimal)
        .and_then(decimals)
        .unwrap_or(usize::MAX);
    [Prefix::Kibi, Prefix::Mebi, Prefix::Gibi, Prefix::Tebi]
        .into_iter()
        .filter_map(|p| {
            let v = value_in(&x, p)?.abs();
            let in_range = v >= Fraction::int(1) && v < Fraction::int(1024);
            in_range.then(|| Some((decimals(v)?, p))).flatten()
        })
        .filter(|(d, _)| *d < fewest)
        .min_by_key(|(d, _)| *d)
        .map(|(_, p)| Readable::Prefix(p))
}

/// The form of [Format::readable] for a time in seconds: from a minute up, of `s`, `min`, `h` and `d` the one with the
/// fewest decimals, the larger on a tie; below, none.
#[cfg(feature = "time")]
fn readable_time(x: Fraction) -> Option<Readable> {
    use crate::Unit as _;
    use crate::units::{Day, Hour, Minute};
    if x.abs() < Fraction::int(60) {
        return None;
    }
    let units: [(&'static crate::UnitExpr, i128); 3] =
        [(Minute::EXPR, 60), (Hour::EXPR, 3_600), (Day::EXPR, 86_400)];
    let mut best = (
        decimals(x).unwrap_or(usize::MAX),
        Readable::Prefix(Prefix::Unit),
    );
    for (expr, seconds) in units {
        let Some(v) = x.checked_div_int(seconds) else {
            continue;
        };
        if v.abs() < Fraction::int(1) {
            continue;
        }
        if let Some(d) = decimals(v)
            && d <= best.0
        {
            best = (d, Readable::Unit(expr, v));
        }
    }
    Some(best.1)
}

/// How a [Format] writes one value, from [Format::resolve].
#[derive(Copy, Clone)]
struct Resolved {
    prefix: Prefix,
    x: Value,
    /// The power of ten that moves the point of `x`.
    shift: i32,
    /// The power of ten written after the digits.
    exp: i32,
}

/// The powers of ten of a leading digit written without a power of ten after the digits: from 0.001 to under a
/// million.
const PLAIN: core::ops::RangeInclusive<i32> = -3..=5;

/// The power of ten after the digits of a number whose leading digit is at `10^lead` in its prefix: 0 within [PLAIN],
/// else the power by thousands that puts that digit from 1 to 999.
fn exponent(lead: i32) -> i32 {
    if PLAIN.contains(&lead) {
        0
    } else {
        lead.div_euclid(3).saturating_mul(3)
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

/// No unit: a plain number, for a value that has none. It takes no prefix, and nothing follows its digits but a power
/// of ten where [Format::exponent_for] writes one: `0.561`, `561e−9`, `1.23e6`.
///
/// ```
/// use exact_units::format::{Digits, Format, Minus, NoUnit};
///
/// let f = Format::new().digits(Digits::significant(3)).minus(Minus::Sign);
/// assert_eq!(f.value(0.5610334, &NoUnit).to_string(), "0.561");
/// assert_eq!(f.value(-4.0123e-7, &NoUnit).to_string(), "−401e−9");
/// assert_eq!(f.value(1_234_567.0, &NoUnit).to_string(), "1.23e6");
/// ```
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct NoUnit;

impl<'a> Tree<'a> for NoUnit {
    fn node(&self) -> Option<Node<'a, Self>> {
        Some(Node::Named {
            crate_name: None,
            name: "",
            symbol: "",
            names: None,
            dim: Some(Dim::ONE),
            scale: Some(Magnitude::ONE),
        })
    }
}

/// A value to write: a float, or an exact fraction.
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Value {
    /// A float. NaN and the infinities are written by name: `NaN`, `inf`, `-inf`.
    Float(Float),
    /// An exact fraction, as an [Exact](crate::Exact) holds it.
    Exact(Fraction),
}

/// A float of either width. Each has decimal digits of its own: the shortest that read back as that `f32` or that
/// `f64`, so `0.1_f32` is `0.1` and not the `0.10000000149011612` of the `f64` equal to it.
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Float {
    /// An `f32`.
    F32(f32),
    /// An `f64`.
    F64(f64),
}

impl Float {
    /// The same number as an `f64`, exactly.
    #[must_use]
    pub fn to_f64(self) -> f64 {
        match self {
            Float::F32(x) => f64::from(x),
            Float::F64(x) => x,
        }
    }

    /// The number of `prefix` that this number of the unit is, in the same width; `None` for a prefix without a
    /// magnitude.
    fn in_prefix(self, prefix: Prefix) -> Option<Self> {
        let m = prefix.magnitude()?;
        Some(match self {
            Float::F32(x) => Float::F32(Prefix::Unit.ratio_to(prefix)?.apply_f32(x)),
            Float::F64(x) => Float::F64(x / m.to_f64()),
        })
    }
}

impl From<f64> for Value {
    fn from(x: f64) -> Self {
        Value::Float(Float::F64(x))
    }
}

impl From<f32> for Value {
    fn from(x: f32) -> Self {
        Value::Float(Float::F32(x))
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

impl From<u64> for Value {
    fn from(x: u64) -> Self {
        Value::Exact(Fraction::int(i128::from(x)))
    }
}

impl Value {
    /// Below zero; `-0.0` is not.
    fn is_negative(self) -> bool {
        match self {
            Value::Float(x) => x.to_f64() < 0.0,
            Value::Exact(x) => x.is_negative(),
        }
    }

    /// The power of ten of the leading digit as `digits` writes it (9.9996 to 4 digits is `10.00`, at 1); `None` for
    /// zero and for a float that isn't finite.
    fn decade(self, digits: Digits) -> Option<i32> {
        match self {
            Value::Float(x) => {
                let v = x.to_f64();
                if !v.is_finite() || v == 0.0 {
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

/// A value written in a [Format], from [Format::value], or its number alone, from [Format::number].
#[derive(Copy, Clone, Debug)]
pub struct Formatted<'u, E> {
    format: Format,
    value: Value,
    unit: &'u E,
    with_unit: bool,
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
            exp: 0,
        };
        let shown = |prefix| UnitShown(prefix, self.unit, self.with_unit);
        if let Value::Float(x) = self.value
            && let x = x.to_f64()
            && !x.is_finite()
        {
            style.width = None;
            style.unsigned_zero = false;
            let name = if x.is_nan() { "NaN" } else { "inf" };
            return number::write_signed(f, x < 0.0, &style, &name, &shown(Prefix::Unit));
        }
        let plain = Format {
            readable: false,
            ..self.format
        };
        match self.format.readable_form(self.value, self.unit) {
            Some(Readable::Prefix(p)) => {
                let shown = Formatted {
                    format: plain.prefix(p),
                    ..*self
                };
                return fmt::Display::fmt(&shown, f);
            }
            #[cfg(feature = "time")]
            Some(Readable::Unit(expr, v)) => {
                let shown = Formatted {
                    format: plain.prefix(Prefix::Unit),
                    value: Value::Exact(v),
                    unit: &expr,
                    with_unit: self.with_unit,
                };
                return fmt::Display::fmt(&shown, f);
            }
            None => {}
        }
        let r = self.format.resolve(self.value, digits, self.unit);
        style.exp = r.exp;
        let abs = Abs {
            x: r.x,
            shift: r.shift,
            digits,
        };
        number::write_signed(f, r.x.is_negative(), &style, &abs, &shown(r.prefix))
    }
}

/// The unit after a number, with the space before it ([write_unit]); nothing where it is left out.
struct UnitShown<'u, E>(Prefix, &'u E, bool);

impl<'t, E: Tree<'t>> fmt::Display for UnitShown<'_, E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.2 {
            write_unit(self.0, self.1, f)
        } else {
            Ok(())
        }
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
        write!(out, "{}", UnitShown(self.prefix, self.unit, true))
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
            (Value::Float(v), Digits::All) => Decimal::float(v, shift, Digits::All)?.write(f, None),
            (Value::Exact(v), Digits::All) => {
                let v = v.abs();
                if let Some(e) = Expansion::of(v, shift) {
                    return write!(f, "{e}");
                }
                // Format::resolve writes the unit itself where the fraction doesn't fit the prefix
                let in_prefix = v.checked_mul(Fraction::pow10(shift)).ok_or(fmt::Error)?;
                write_fraction(in_prefix, f)
            }
            (x, d) => Decimal::rounded(x, shift, d)?.write(f, None),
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
    Decimal::integer(q, d)?.write(f, None)
}

/// `n` significant digits, and 1 for 0.
const fn one_at_least(n: u8) -> NonZeroU8 {
    match NonZeroU8::new(n) {
        Some(n) => n,
        None => NonZeroU8::MIN,
    }
}

/// A number's digits, worked out and not yet written: zeros stand before and after where the digits don't reach. No
/// digits is zero.
#[derive(Copy, Clone, Debug)]
struct Decimal {
    digits: Sci,
    /// The power of ten of the first digit.
    exp: i32,
    /// How many digits are written after the point.
    decimals: i32,
}

impl Decimal {
    /// `|x · 10^shift|` rounded as `digits` says, on the exact value where a [Fraction] holds it.
    fn rounded(x: Value, shift: i32, digits: Digits) -> Result<Self, fmt::Error> {
        let (exact, float) = match x {
            Value::Exact(v) => (Some(v), v.to_f64()),
            Value::Float(v) => (Fraction::from_f64(v.to_f64()), v.to_f64()),
        };
        match exact.and_then(|v| exact_digits(v, shift, digits)) {
            Some((q, d)) => Self::integer(q, d),
            None => Self::float(Float::F64(float), shift, digits),
        }
    }

    /// `q · 10^-d`, as [integer_digits] writes it.
    fn integer(q: u128, d: i32) -> Result<Self, fmt::Error> {
        let digits = Sci::int(q)?;
        let len = i32::try_from(digits.digits().len()).map_err(|_| fmt::Error)?;
        Ok(Decimal {
            digits,
            exp: len.saturating_sub(1).saturating_sub(d),
            decimals: d.max(0),
        })
    }

    /// Zero with `decimals` digits after the point.
    fn zero(decimals: i32) -> Self {
        Decimal {
            digits: Sci::new(),
            exp: 0,
            decimals,
        }
    }

    /// `|v| · 10^shift` from the float's own decimal digits: its shortest ones for [Digits::All], else rounded by
    /// Rust's float formatting, which is exact on the float. Other digits are for a float no [Fraction] holds (below
    /// 2⁻¹⁰⁷, or from 2¹⁸³ up), and digits past [SCI_DIGITS] are written as zeros.
    fn float(v: Float, shift: i32, digits: Digits) -> Result<Self, fmt::Error> {
        let is_zero = v.to_f64() == 0.0;
        let (precision, decimals) = match digits {
            Digits::All => (None, None),
            Digits::Significant(s) => (Some(usize::from(s.get()).saturating_sub(1)), None),
            Digits::Decimals(d) => {
                let d = i32::from(d);
                if is_zero {
                    return Ok(Self::zero(d));
                }
                let shortest = Sci::of(v, None).ok_or(fmt::Error)?;
                // the significant digits down to 10^-d in the prefix
                let n = shortest.exp().saturating_add(shift).saturating_add(d);
                if n < 0 {
                    return Self::integer(u128::from(n == -1 && shortest.past_half()), d);
                }
                (Some(usize::try_from(n).map_err(|_| fmt::Error)?), Some(d))
            }
        };
        if is_zero {
            let shown = precision.and_then(|p| i32::try_from(p).ok()).unwrap_or(0);
            return Ok(Self::zero(shown));
        }
        let s = Sci::of(v, precision).ok_or(fmt::Error)?;
        let exp = s.exp().saturating_add(shift);
        let len = i32::try_from(s.digits().len()).map_err(|_| fmt::Error)?;
        let decimals = match (decimals, precision) {
            (Some(d), _) => d,
            (None, Some(p)) => i32::try_from(p)
                .map_err(|_| fmt::Error)?
                .saturating_sub(exp)
                .max(0),
            (None, None) => len.saturating_sub(1).saturating_sub(exp).max(0),
        };
        Ok(Decimal {
            digits: s,
            exp,
            decimals,
        })
    }

    /// How many digits are written before the point, one at least.
    fn ints(&self) -> i32 {
        if self.digits.digits().is_empty() {
            1
        } else {
            self.exp.max(0).saturating_add(1)
        }
    }

    /// The digits, with `group` between the thousands before the point.
    fn write(&self, f: &mut fmt::Formatter<'_>, group: Option<char>) -> fmt::Result {
        let at = |p: i32| -> char {
            let i = self
                .exp
                .checked_sub(p)
                .and_then(|i| usize::try_from(i).ok());
            i.and_then(|i| self.digits.digits().get(i))
                .map_or('0', |&b| char::from(b))
        };
        for p in (0..self.ints()).rev() {
            f.write_char(at(p))?;
            if let Some(group) = group
                && p > 0
                && p.checked_rem(3) == Some(0)
            {
                f.write_char(group)?;
            }
        }
        if self.decimals > 0 {
            f.write_char('.')?;
            for p in 1..=self.decimals {
                f.write_char(at(p.saturating_neg()))?;
            }
        }
        Ok(())
    }
}

/// The digits [Sci] keeps; a float's digits past them are written as zeros.
const SCI_DIGITS: usize = 48;

/// The digits and the power of ten of a number as `{:e}` writes it, read as it is written, without the text.
#[derive(Copy, Clone, Debug)]
struct Sci {
    digits: [u8; SCI_DIGITS],
    len: usize,
    in_exp: bool,
    exp_neg: bool,
    exp: i32,
}

impl Sci {
    /// Whether the number is above half of the power of ten after its first digit's: 5.1, not 5.
    fn past_half(&self) -> bool {
        let first = self.digits().first().copied();
        first.is_some_and(|c| c > b'5' || (c == b'5' && self.len > 1))
    }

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
    fn of(x: Float, precision: Option<usize>) -> Option<Sci> {
        let mut s = Sci::new();
        match (x, precision) {
            // rounded from the exact value, which both widths have in common
            (_, Some(p)) => write!(s, "{:.*e}", p, x.to_f64().abs()),
            (Float::F32(x), None) => write!(s, "{:e}", x.abs()),
            (Float::F64(x), None) => write!(s, "{:e}", x.abs()),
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
