//! A number that is written again and again in one place: a readout, a lane's scale, a table's cell. [Field] is how it
//! is written, [Held] what one place remembers between two writes.

use super::number::{Count, Exponent};
use super::{
    Decimal, Digits, FIGURE_SPACE, Float, Format, MINUS_SIGN, Minus, Sci, UnitText, Value, choose,
    exponent, one_at_least,
};
use crate::exact::decimal::Expansion;
use crate::exact::value_in;
use crate::tree::{Tree, is_ratio};
use crate::{Fraction, Prefix};
use core::fmt::{self, Write as _};
use core::num::NonZeroU8;

/// U+2009 THIN SPACE, which a [Field] writes between thousands: `1 200`. [Format] writes none.
pub const THIN_SPACE: char = '\u{2009}';

/// U+2013 EN DASH, which a [Field] writes where there is no value.
pub const DASH: char = '\u{2013}';

/// U+2008 PUNCTUATION SPACE: a space as wide as a point, for the point a number doesn't have.
const POINT_SPACE: char = '\u{2008}';

/// The most digits a [Field] writes after the point.
const DECIMALS_MAX: u8 = 30;

/// How many digits a [Field] writes after the point.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Decimals {
    /// This many in every prefix.
    Places(u8),
    /// Down to the step the source can tell apart, `10^step` of the unit without a prefix, and `most` at most. With a
    /// step of −6 (1 µs) a time has none in µs and three in ms.
    DownTo {
        /// The power of ten of the step.
        step: i8,
        /// The most digits after the point, for a prefix far above the step.
        most: u8,
    },
    /// As many as give the range's larger end this many significant digits, as [Format::over] does. A live field
    /// without a range has one less than this in every prefix, and a still one gives them to its own value.
    Significant(NonZeroU8),
}

impl Decimals {
    /// [Decimals::Significant] of `n`, and of 1 for 0.
    #[must_use]
    pub const fn significant(n: u8) -> Self {
        Decimals::Significant(one_at_least(n))
    }

    /// The digits after the point in a prefix of `10^pow10`, for a leading digit at `10^lead` in that prefix.
    fn count(self, pow10: i32, lead: i32) -> u8 {
        let n = match self {
            Decimals::Places(n) => i32::from(n),
            Decimals::DownTo { step, most } => {
                pow10.saturating_sub(i32::from(step)).min(i32::from(most))
            }
            Decimals::Significant(n) => i32::from(n.get()).saturating_sub(1).saturating_sub(lead),
        };
        u8::try_from(n.clamp(0, i32::from(DECIMALS_MAX))).unwrap_or(DECIMALS_MAX)
    }
}

/// Whether a [Field] keeps a place for its sign.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum SignPlace {
    /// Always, so that a sign that appears moves nothing.
    Kept,
    /// Once a number or an end of the range is negative: for a quantity that hardly ever is, a duration or a size.
    WhenNegative,
    /// Always, and a number above zero has a `+`: for a distance.
    Plus,
}

/// How a number that changes in place is written, so that nothing beside it moves: its decimals, its prefix, the
/// place of its sign and its width. Only settings, [Copy] and `const`: one field serves every place that writes alike,
/// and each of them has a [Held] of its own, a few bytes.
///
/// ```
/// # #[cfg(feature = "time")] {
/// use exact_units::Unit;
/// use exact_units::format::{Decimals, Field, Held, SignPlace};
/// use exact_units::units::Second;
///
/// // the settings, shared: a duration known to 1 µs
/// const DURATION: Field = Field::live(Decimals::DownTo { step: -6, most: 3 })
///     .sign(SignPlace::WhenNegative)
///     .room(5);
/// // the state, one per readout
/// let mut held = Held::new();
/// let mut text = |s: f64| DURATION.show(&mut held, Some(s), &Second::EXPR).to_string();
/// assert_eq!(text(998e-6), "\u{2007}\u{2009}998 µs");
/// assert_eq!(text(1.001e-3), "1\u{2009}001 µs");
/// assert_eq!(text(1.2e-3), "1.200 ms");
/// assert_eq!(text(0.999e-3), "0.999 ms");
/// # }
/// ```
///
/// - Decimals: as many as [Decimals] says, for every value.
/// - Prefix: that of the range ([range](Self::range)), or the one set ([prefix](Self::prefix)). A field without
///   either follows its value, with a margin: up from 1 200, down under 0.8 of the larger unit.
/// - Width: a place for the sign ([SignPlace]) and for the integer digits of the range. A longer number widens it, and
///   it stays so until the range is set anew.
/// - A minus is U+2212, a [THIN_SPACE] stands between thousands, and a number that rounds to zero has no sign.
/// - No value, and NaN, is a [DASH] at the last digit's place; the unit stays. An infinity is `∞` there, with its sign.
/// - The unit has a place too: `s` is as wide as `ms` where the prefix may change.
///
/// A [still](Self::still) field is for a value that doesn't change under the eye: a card, a table's cell. The text is
/// for a person: a reader takes [Format]'s, not one with spaces between thousands.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Field {
    decimals: Decimals,
    still: bool,
    prefix: Option<Prefix>,
    sign: SignPlace,
    room: u8,
}

impl Field {
    /// A number that changes while a person looks at it: steady first. It has a place for its sign.
    #[must_use]
    pub const fn live(decimals: Decimals) -> Self {
        Field {
            decimals,
            still: false,
            prefix: None,
            sign: SignPlace::Kept,
            room: 0,
        }
    }

    /// A number that stays as it is: exact first. It has as many decimals as the value has and `most` at most, with a
    /// `~` before a value those don't hold, and without a range the prefix [Format] chooses for it.
    ///
    /// Written with one [Held], numbers align on the decimal mark: [measure](Self::measure) every row first.
    ///
    /// ```
    /// # #[cfg(feature = "electrical")] {
    /// use exact_units::Unit;
    /// use exact_units::format::{Decimals, Field, Held};
    /// use exact_units::units::Volt;
    ///
    /// let card = Field::still(Decimals::Places(3));
    /// let text = |x: f64| card.show(&mut Held::new(), Some(x), &Volt::EXPR).to_string();
    /// assert_eq!(text(1.2), "1.2 V");
    /// assert_eq!(text(1.23456), "~1.235 V");
    /// # }
    /// ```
    #[must_use]
    pub const fn still(most: Decimals) -> Self {
        Field {
            still: true,
            sign: SignPlace::WhenNegative,
            ..Self::live(most)
        }
    }

    /// With every value in `prefix`, as [Format::prefix] takes it.
    #[must_use]
    pub const fn prefix(self, prefix: Prefix) -> Self {
        Field {
            prefix: Some(prefix),
            ..self
        }
    }

    /// With the sign's place as `sign` says.
    #[must_use]
    pub const fn sign(self, sign: SignPlace) -> Self {
        Field { sign, ..self }
    }

    /// With room for a number of `cells` characters from the start, its sign, point and thin spaces counted: 5 for
    /// `1 200`. For a field without a range, which otherwise widens at its first longer number.
    #[must_use]
    pub const fn room(self, cells: u8) -> Self {
        Field {
            room: cells,
            ..self
        }
    }

    /// Sets the range of `held` anew, from `lo` to `hi` of `unit`: one prefix for every value, the decimals and the
    /// width of its ends. The prefix `held` has stays within the margin, so a range that wanders around a limit
    /// doesn't flip it. What the width had grown to is forgotten.
    ///
    /// ```
    /// # #[cfg(feature = "electrical")] {
    /// use exact_units::Unit;
    /// use exact_units::format::{Decimals, Field, Held};
    /// use exact_units::units::Ampere;
    ///
    /// let lane = Field::live(Decimals::significant(4));
    /// let mut held = Held::new();
    /// lane.range(&mut held, -2.0, 2.0, &Ampere::EXPR);
    /// let mut text = |x: Option<f64>| lane.show(&mut held, x, &Ampere::EXPR).to_string();
    /// assert_eq!(text(Some(0.012)), "\u{2007}0.012 A");
    /// assert_eq!(text(Some(-0.0002)), "\u{2007}0.000 A");
    /// assert_eq!(text(Some(-0.012)), "−0.012 A");
    /// assert_eq!(text(None), "\u{2007}\u{2007}\u{2008}\u{2007}\u{2007}– A");
    /// # }
    /// ```
    pub fn range<'t, E: Tree<'t>>(
        &self,
        held: &mut Held,
        lo: impl Into<Value>,
        hi: impl Into<Value>,
        unit: &E,
    ) {
        self.set(held, [lo.into(), hi.into()], None, unit, false);
    }

    /// [range](Self::range), with at least the decimals that [Decimals::Significant] gives `step`, as
    /// [Format::over_step] does: with the span as the step, the values of a narrow range far from zero read apart.
    pub fn range_step<'t, E: Tree<'t>>(
        &self,
        held: &mut Held,
        (lo, hi): (impl Into<Value>, impl Into<Value>),
        step: impl Into<Value>,
        unit: &E,
    ) {
        self.set(held, [lo.into(), hi.into()], Some(step.into()), unit, false);
    }

    /// Widens the range of `held` so that it takes in `lo` to `hi`, for a range that follows live data. The width only
    /// grows, the decimals stay, and the prefix changes only for a larger one, past the margin, and the decimals with
    /// it. Without a range yet, this is [range](Self::range).
    pub fn grow<'t, E: Tree<'t>>(
        &self,
        held: &mut Held,
        lo: impl Into<Value>,
        hi: impl Into<Value>,
        unit: &E,
    ) {
        let grows = held.set_by == SetBy::Range;
        self.set(held, [lo.into(), hi.into()], None, unit, grows);
    }

    /// `x` of `unit` written in the place `held` belongs to, `None` for no value. `held` then has the width and the
    /// prefix written.
    pub fn show<'u, 't, E: Tree<'t>>(
        &self,
        held: &mut Held,
        x: Option<impl Into<Value>>,
        unit: &'u E,
    ) -> FieldText<'u, E> {
        let x = x.map(Into::into);
        if held.set_by != SetBy::Range {
            self.follow(held, x, unit);
        }
        let number = self.lay_out(held, x);
        FieldText {
            number,
            unit: FieldUnit {
                text: UnitText {
                    prefix: held.scale_or_unit().prefix,
                    unit,
                },
                cells: held.unit_cells,
            },
        }
    }

    /// Widens `held` for `x` without writing it: for the rows of a column, before the first of them is written, so that
    /// all have one width and the numbers align on the decimal mark.
    pub fn measure<'t, E: Tree<'t>>(&self, held: &mut Held, x: Option<impl Into<Value>>, unit: &E) {
        self.show(held, x, unit);
    }

    /// [range](Self::range), [range_step](Self::range_step) and, where it `grows`, [grow](Self::grow).
    fn set<'t, E: Tree<'t>>(
        &self,
        held: &mut Held,
        ends: [Value; 2],
        step: Option<Value>,
        unit: &E,
        grows: bool,
    ) {
        let before = held.scale;
        let lead = ends.iter().copied().filter_map(Lead::of).reduce(Lead::max);
        let mut scale = self.scale(before, lead, unit).unwrap_or(Scale::UNIT);
        if grows
            && let Some(before) = before
            && scale.pow10() < before.pow10()
        {
            scale = before;
        }
        if !grows {
            *held = Held::new();
        }
        if !grows || before != Some(scale) {
            held.decimals = self.decimals_over(scale, ends, step);
            held.ints = 0;
        }
        held.scale = Some(scale);
        held.set_by = SetBy::Range;
        held.unit_cells = held.unit_cells.max(unit_cells(scale.prefix, unit));
        if !self.still {
            for end in ends {
                self.lay_out(held, Some(end));
            }
        }
    }

    /// The decimals of every value of a range in `scale`.
    fn decimals_over(&self, scale: Scale, ends: [Value; 2], step: Option<Value>) -> u8 {
        let end = ends
            .into_iter()
            .filter_map(|x| self.lead_in(scale, x))
            .max();
        let pow10 = scale.pow10();
        let by_end = self.decimals.count(pow10, end.unwrap_or(0));
        let Decimals::Significant(_) = self.decimals else {
            return by_end;
        };
        let step = step.and_then(|x| scale.apply(x).decade(Digits::All));
        step.map_or(by_end, |lead| by_end.max(self.decimals.count(pow10, lead)))
    }

    /// The power of ten of the first digit of `x` in `scale`, rounded to the significant digits asked for.
    fn lead_in(&self, scale: Scale, x: Value) -> Option<i32> {
        let digits = match self.decimals {
            Decimals::Significant(n) => Digits::Significant(n),
            Decimals::Places(_) | Decimals::DownTo { .. } => Digits::All,
        };
        scale.apply(x).decade(digits)
    }

    /// The scale, the decimals and the unit's place of a field without a range, for `x`.
    fn follow<'t, E: Tree<'t>>(&self, held: &mut Held, x: Option<Value>, unit: &E) {
        let lead = x.and_then(Lead::of);
        let before = held.scale.filter(|_| !self.still || lead.is_none());
        let scale = self.scale(before, lead, unit);
        let started = held.set_by == SetBy::Value;
        if started && scale == held.scale && !self.still {
            return;
        }
        held.scale = scale;
        if !self.still {
            held.ints = 0;
        }
        let scale = scale.unwrap_or(Scale::UNIT);
        let own = x
            .filter(|_| self.still)
            .and_then(|x| self.lead_in(scale, x));
        held.decimals = self.decimals.count(scale.pow10(), own.unwrap_or(0));
        let mut cells = unit_cells(scale.prefix, unit);
        if !started && !self.still && self.prefix.is_none() {
            // the unit's place for every prefix that may come
            let other = if is_ratio(unit) {
                Prefix::Micro
            } else {
                Prefix::Milli
            };
            for p in [Prefix::Unit, other, Prefix::Kilo] {
                cells = cells.max(unit_cells(self.format().fit(p, unit), unit));
            }
        }
        held.unit_cells = held.unit_cells.max(cells);
        held.set_by = SetBy::Value;
    }

    /// The format with this field's prefix, for its rule on the prefixes a unit takes.
    fn format(&self) -> Format {
        let format = Format::new();
        self.prefix.map_or(format, |p| format.prefix(p))
    }

    /// The scale for a number of `lead`: the prefix set, else the one of `before` within the margin, else the one
    /// [Format] chooses. That of `before` where there is no digit to go by.
    fn scale<'t, E: Tree<'t>>(
        &self,
        before: Option<Scale>,
        lead: Option<Lead>,
        unit: &E,
    ) -> Option<Scale> {
        if let Some(p) = self.prefix {
            return Some(Scale {
                prefix: self.format().fit(p, unit),
                exp: 0,
            });
        }
        let Some(lead) = lead else {
            return before;
        };
        if let Some(before) = before {
            let pow10 = before.pow10();
            let stays = Scale::of(lead.less_a_fifth, unit).pow10() <= pow10
                && Scale::of(lead.more_a_quarter, unit).pow10() >= pow10;
            if stays {
                return Some(before);
            }
        }
        Some(Scale::of(lead.decade, unit))
    }

    /// The digits of `x` at the scale of `held`, at its width, which grows for them.
    fn lay_out(&self, held: &mut Held, x: Option<Value>) -> FieldNumber {
        let scale = held.scale_or_unit();
        let (body, rounded) = match x {
            Some(Value::Float(v)) if v.to_f64().is_infinite() => (Body::Infinity, false),
            Some(Value::Float(v)) if v.to_f64().is_nan() => (Body::Nothing, false),
            None => (Body::Nothing, false),
            Some(x) => match self.digits(scale.apply(x), held.decimals) {
                Ok((digits, rounded)) => (Body::Digits(digits), rounded),
                Err(e) => (Body::Failed(e), false),
            },
        };
        let is_zero =
            matches!(&body, Body::Digits(d) if d.digits.digits().iter().all(|&c| c == b'0'));
        let negative = x.is_some_and(Value::is_negative) && !is_zero;
        let is_number = matches!(body, Body::Digits(_) | Body::Infinity);
        let sign = match (negative, self.sign) {
            (true, _) => Some(MINUS_SIGN),
            (false, SignPlace::Plus) if is_number && !is_zero => Some('+'),
            (false, _) => None,
        };
        held.negative |= negative;
        held.rounded |= rounded;
        let exp = Exponent {
            exp: i32::from(scale.exp),
            minus: Minus::Sign,
        };
        let (ints, decimals, exp_cells) = match &body {
            Body::Digits(d) => (d.ints(), d.decimals, cells(&exp)),
            _ => (1, 0, 0),
        };
        let own_tail = decimal_cells(decimals);
        let mut tail = own_tail;
        // a dash that comes before the first number has that number's decimals already
        let mut place = decimal_cells(i32::from(held.decimals));
        if self.still {
            tail = held.tail.max(own_tail);
            held.tail = tail;
            place = tail;
        }
        let ints_and_exp = grouped_cells(ints).saturating_add(exp_cells);
        held.ints = held.ints.max(ints_and_exp);
        let sign_place = self.sign != SignPlace::WhenNegative || held.negative;
        held.cells = (held.ints)
            .saturating_add(place)
            .saturating_add(u16::from(sign_place))
            .saturating_add(u16::from(held.rounded))
            .max(held.cells)
            .max(u16::from(self.room));
        let used = ints_and_exp
            .saturating_add(tail)
            .saturating_add(u16::from(sign.is_some()))
            .saturating_add(u16::from(rounded));
        let under_dash = if self.still { 0 } else { held.decimals };
        FieldNumber {
            fill: Fill {
                cells: held.cells.saturating_sub(used),
                before: match body {
                    Body::Digits(_) => Before::Digits(grouped_cells(ints)),
                    _ => Before::Dash(u16::from(under_dash)),
                },
            },
            sign,
            rounded,
            body,
            exp,
            tail: Tail {
                cells: tail.saturating_sub(own_tail),
                point: own_tail == 0,
            },
        }
    }

    /// The digits of `x · 10^shift` with `decimals` after the point, or as many as it has where the field is still;
    /// and whether a still one is rounded for it.
    fn digits(
        &self,
        Scaled { x, shift }: Scaled,
        decimals: u8,
    ) -> Result<(Decimal, bool), fmt::Error> {
        let most = Digits::Decimals(decimals);
        if !self.still {
            return Ok((Decimal::rounded(x, shift, most)?, false));
        }
        let every = match x {
            Value::Float(v) => Some(Decimal::float(v, shift, Digits::All)?),
            Value::Exact(v) => Expansion::of(v.abs(), shift)
                .filter(Expansion::ends)
                .and_then(|e| {
                    let d = i32::try_from(e.decimals()).ok()?;
                    let q = super::rounded(v, d.checked_add(shift)?)?;
                    Decimal::integer(q.unsigned_abs(), d).ok()
                }),
        };
        match every.filter(|d| d.decimals <= i32::from(decimals)) {
            Some(d) => Ok((d, false)),
            None => Ok((Decimal::rounded(x, shift, most)?, true)),
        }
    }
}

/// What one place that writes a [Field] remembers between two writes: the prefix, the decimals and the widths. It
/// belongs to one unit; for another, start with a new one.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct Held {
    /// `None` until a number other than zero, or a range, says which.
    scale: Option<Scale>,
    /// The characters of a number.
    cells: u16,
    /// The characters before the point, without a sign, and of a power of ten: since the last change of prefix for a
    /// live field, of every row for a still one.
    ints: u16,
    /// The characters after the last integer digit, of the rows of a still field.
    tail: u16,
    unit_cells: u16,
    decimals: u8,
    set_by: SetBy,
    /// Whether a number was negative.
    negative: bool,
    /// Whether a still number was rounded.
    rounded: bool,
}

// a table has ten thousand of them
const _: () = assert!(size_of::<Held>() <= 18, "Held grew");

impl Held {
    /// Nothing remembered.
    #[must_use]
    pub const fn new() -> Self {
        Held {
            scale: None,
            cells: 0,
            ints: 0,
            tail: 0,
            unit_cells: 0,
            decimals: 0,
            set_by: SetBy::Nothing,
            negative: false,
            rounded: false,
        }
    }

    /// The characters every number takes now, spaces counted: in a font of one width, the number's width.
    #[must_use]
    pub const fn number_cells(&self) -> u16 {
        self.cells
    }

    /// The characters every unit takes now, spaces counted.
    #[must_use]
    pub const fn unit_cells(&self) -> u16 {
        self.unit_cells
    }

    fn scale_or_unit(&self) -> Scale {
        self.scale.unwrap_or(Scale::UNIT)
    }
}

/// What set the scale, the decimals and the unit's place of a [Held].
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Default)]
enum SetBy {
    #[default]
    Nothing,
    /// The values of a field without a range.
    Value,
    Range,
}

/// A prefix, and the power of ten after the digits where no prefix fits.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
struct Scale {
    prefix: Prefix,
    exp: i16,
}

impl Scale {
    const UNIT: Scale = Scale {
        prefix: Prefix::Unit,
        exp: 0,
    };

    /// The scale [Format] chooses for a first digit at `10^decade`.
    fn of<'t, E: Tree<'t>>(decade: i32, unit: &E) -> Self {
        let prefix = choose::choose(unit, Some(decade));
        let k = i32::from(prefix.pow10().unwrap_or(0));
        Scale {
            prefix,
            // a float's is from −324 to 308, a fraction's nearer to 0
            exp: i16::try_from(exponent(decade.saturating_sub(k))).unwrap_or(0),
        }
    }

    /// Its power of ten; of a binary prefix the one below it.
    fn pow10(self) -> i32 {
        let k = match self.prefix.pow10() {
            Some(k) => i32::from(k),
            None => (self.prefix.magnitude())
                .and_then(|m| Sci::of(Float::F64(m.to_f64()), None))
                .map_or(0, |s| s.exp()),
        };
        k.saturating_add(i32::from(self.exp))
    }

    /// `x` in this scale.
    fn apply(self, x: Value) -> Scaled {
        if self.prefix.pow10().is_some() {
            let shift = self.pow10().saturating_neg();
            return Scaled { x, shift };
        }
        // unchanged for a prefix without a magnitude
        let float = |v: Float| Value::Float(v.in_prefix(self.prefix).unwrap_or(v));
        let x = match x {
            Value::Float(v) => float(v),
            Value::Exact(v) => value_in(&v, self.prefix)
                .map_or_else(|| float(Float::F64(v.to_f64())), Value::Exact),
        };
        Scaled { x, shift: 0 }
    }
}

/// The value `x · 10^shift`.
#[derive(Copy, Clone)]
struct Scaled {
    x: Value,
    shift: i32,
}

impl Scaled {
    /// The power of ten of its first digit, as [Value::decade].
    fn decade(self, digits: Digits) -> Option<i32> {
        Some(self.x.decade(digits)?.saturating_add(self.shift))
    }
}

/// Where a number stands among the prefixes: the power of ten of its first digit, and of what the margin compares.
/// Read from the decimal digits, so that 0.0012 s is 1 200 µs, not the float just below it.
#[derive(Copy, Clone)]
struct Lead {
    decade: i32,
    /// Of the number divided by 1.2: at 1 000 from 1 200 up.
    less_a_fifth: i32,
    /// Of the number divided by 0.8: at 1 from 0.8 up.
    more_a_quarter: i32,
}

impl Lead {
    /// `None` for zero and for a float that isn't finite.
    fn of(x: Value) -> Option<Self> {
        let (decade, from_12, from_8) = match x {
            Value::Float(v) => {
                let float = v.to_f64();
                if !float.is_finite() || float == 0.0 {
                    return None;
                }
                let s = Sci::of(v, None)?;
                let digit = |i: usize| s.digits().get(i).copied().unwrap_or(b'0');
                let from_12 = (digit(0), digit(1)) >= (b'1', b'2');
                (s.exp(), from_12, digit(0) >= b'8')
            }
            Value::Exact(v) => {
                let decade = x.decade(Digits::All)?;
                // the number from 1 to under 10
                let lead = v
                    .abs()
                    .checked_mul(Fraction::pow10(decade.saturating_neg()));
                let from = |x: Fraction| lead.is_some_and(|l| l >= x);
                let from_12 = from(Fraction::new(6, 5));
                (decade, from_12, from(Fraction::int(8)))
            }
        };
        Some(Lead {
            decade,
            less_a_fifth: decade.saturating_sub(i32::from(!from_12)),
            more_a_quarter: decade.saturating_add(i32::from(from_8)),
        })
    }

    /// That of the larger number.
    fn max(self, other: Self) -> Self {
        Lead {
            decade: self.decade.max(other.decade),
            less_a_fifth: self.less_a_fifth.max(other.less_a_fifth),
            more_a_quarter: self.more_a_quarter.max(other.more_a_quarter),
        }
    }
}

/// A number and its unit as a [Field] writes them, from [Field::show]: `−0.012 A`. The parts stand apart in
/// [number](Self::number) and [unit](Self::unit), for a column each.
#[derive(Copy, Clone, Debug)]
pub struct FieldText<'u, E> {
    number: FieldNumber,
    unit: FieldUnit<'u, E>,
}

impl<'u, E> FieldText<'u, E> {
    /// The number at its width, spaces before it.
    #[must_use]
    pub const fn number(&self) -> &FieldNumber {
        &self.number
    }

    /// The unit at its width, spaces after it, without the space before it.
    #[must_use]
    pub const fn unit(&self) -> &FieldUnit<'u, E> {
        &self.unit
    }
}

impl<'t, E: Tree<'t>> fmt::Display for FieldText<'_, E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.number)?;
        if self.unit.cells > 0 {
            write!(f, " {}", self.unit)?;
        }
        Ok(())
    }
}

/// The number of a [FieldText], at its width.
#[derive(Copy, Clone, Debug)]
pub struct FieldNumber {
    fill: Fill,
    rounded: bool,
    sign: Option<char>,
    body: Body,
    exp: Exponent,
    tail: Tail,
}

impl FieldNumber {
    /// Whether a number is written: not the dash, and not `∞`.
    #[must_use]
    pub const fn is_number(&self) -> bool {
        matches!(self.body, Body::Digits(_))
    }
}

impl fmt::Display for FieldNumber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.fill)?;
        if self.rounded {
            f.write_char('~')?;
        }
        if let Some(sign) = self.sign {
            f.write_char(sign)?;
        }
        match &self.body {
            Body::Digits(d) => {
                d.write(f, Some(THIN_SPACE))?;
                write!(f, "{}", self.exp)?;
            }
            Body::Infinity => f.write_char('∞')?,
            Body::Nothing => f.write_char(DASH)?,
            Body::Failed(e) => return Err(*e),
        }
        write!(f, "{}", self.tail)
    }
}

/// The unit of a [FieldText], at its width.
#[derive(Copy, Clone, Debug)]
pub struct FieldUnit<'u, E> {
    text: UnitText<'u, E>,
    cells: u16,
}

impl<'t, E: Tree<'t>> fmt::Display for FieldUnit<'_, E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.text)?;
        for _ in cells(&self.text)..self.cells {
            f.write_char(FIGURE_SPACE)?;
        }
        Ok(())
    }
}

#[derive(Copy, Clone, Debug)]
enum Body {
    Digits(Decimal),
    Infinity,
    Nothing,
    /// Digits that could not be worked out, which writing says.
    Failed(fmt::Error),
}

/// The spaces before a number: each as wide as what stands in its place in a longer number.
#[derive(Copy, Clone, Debug)]
struct Fill {
    cells: u16,
    before: Before,
}

/// What a [Fill] stands before.
#[derive(Copy, Clone, Debug)]
enum Before {
    /// Integer digits of this many characters.
    Digits(u16),
    /// A dash at the last of this many decimals, or at the last integer digit for none.
    Dash(u16),
}

impl Fill {
    /// The space `i` characters left of what it stands before.
    fn at(self, i: u16) -> char {
        let int = match self.before {
            Before::Digits(ints) => ints.checked_add(i),
            Before::Dash(0) => i.checked_add(1),
            Before::Dash(decimals) => {
                if i.checked_add(1) == Some(decimals) {
                    return POINT_SPACE;
                }
                i.checked_sub(decimals)
            }
        };
        // three digits, then a thin space, but none at the very left
        let group = int.is_some_and(|int| int.checked_rem(4) == Some(3));
        if group && i.checked_add(1) != Some(self.cells) {
            THIN_SPACE
        } else {
            FIGURE_SPACE
        }
    }
}

impl fmt::Display for Fill {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for i in (0..self.cells).rev() {
            f.write_char(self.at(i))?;
        }
        Ok(())
    }
}

/// The spaces after a still number with fewer decimals than another row.
#[derive(Copy, Clone, Debug)]
struct Tail {
    cells: u16,
    /// Whether the point is missing too.
    point: bool,
}

impl fmt::Display for Tail {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for i in 0..self.cells {
            f.write_char(if i == 0 && self.point {
                POINT_SPACE
            } else {
                FIGURE_SPACE
            })?;
        }
        Ok(())
    }
}

/// The characters of `ints` integer digits with a space between thousands.
fn grouped_cells(ints: i32) -> u16 {
    let ints = u16::try_from(ints).unwrap_or(u16::MAX);
    ints.saturating_add(ints.saturating_sub(1).checked_div(3).unwrap_or(0))
}

/// The characters of a point and `decimals` digits after it, none for none.
fn decimal_cells(decimals: i32) -> u16 {
    match u16::try_from(decimals) {
        Ok(0) | Err(_) => 0,
        Ok(d) => d.saturating_add(1),
    }
}

/// The characters of `unit` in `prefix`.
fn unit_cells<'t, E: Tree<'t>>(prefix: Prefix, unit: &E) -> u16 {
    cells(&UnitText { prefix, unit })
}

/// The characters `text` writes.
fn cells(text: &impl fmt::Display) -> u16 {
    let mut count = Count(0);
    // counting refuses nothing; a text that refuses itself says so where it is written
    if write!(count, "{text}").is_err() {
        return 0;
    }
    u16::try_from(count.0).unwrap_or(u16::MAX)
}
