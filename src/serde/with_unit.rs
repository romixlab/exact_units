//! A [Fixed] or an [Exact] field as text with its unit, `"1.5 ms"`: `#[serde(with =
//! "exact_units::serde::with_unit")]`, and [option] for an `Option` of one. No alloc: the text is written with
//! `collect_str` and read from the `&str` the format hands over.
//!
//! Written as `{:#}` writes it: the value in the unit itself, exact where the steps are a fraction of integers
//! whose decimal ends (`0.0015 s`, a [Q15](crate::Q15) of 0.8 as `0.79998779296875`), else a float near it after a
//! `≈` (`≈0.5000076295109483`, a [Duty16](crate::Duty16) of 1/65535 steps; a scale with π). A text is written only
//! where it reads back as the same value, bit for bit; else serializing is an error, and the field needs the plain
//! number. Every value of an integer storage below 2⁵¹ steps and of a float storage in a power of ten has a text; what
//! can fail is a value beside another one with the same `≈` digits, such as an `f64` in steps of π/180.
//!
//! Read: a decimal number (`1.5`, `-2e-3`, `1_000`), then the field's unit, with or without an SI prefix (`1.5 ms`,
//! `1500 µs` or `1500 us`, `0.0015 s`; a binary prefix too, `4 KiB`), the space optional. Only a prefix the unit
//! takes: `5 min`, never `5 mmin`. A ratio takes `%`, `‰`,
//! `ppm` and `ppb`, or nothing. Square and cubic metres read as `{}` writes them: `5 mm²` (10⁻⁶ m², and `5 m(m²)` is
//! 10⁻³ m²), `5 cm³/kg`, and litres on a volume and a volume flow, `5 mL/s` as well as `5 cm³/s`. A quotient reads with
//! a prefix on either side, as people write it, whichever spelling `{}` writes for the field: `5 µS/cm` and `5 uS/cm`,
//! `5 mg/L` and `5 g/m³`, `5 dB/km`, and the older `5 m(dB/m)`. The value goes into the field's scale and storage
//! exactly, else it is an error that says why:
//!
//! - not the field's unit: `"5 kg" is not in s (with or without an SI prefix)`;
//! - not a whole number of steps: `"1.2345 ms" is not a whole number of 1 µs steps`, with the nearest values the
//!   field can hold;
//! - marked `≈`, but not the text `{:#}` writes for exactly one value of the field: `"≈0.5" is approximate`;
//! - past the storage: `"70 s" doesn't fit u16 in 1 ms steps`;
//! - outside the bounds, as the plain number is: `6000 ms is out of 1..=5000 ms (Second, u16)`.
//!
//! A float storage takes the float nearest the value, rounded once where the field's scale is a power of ten or the
//! number of steps is a fraction of `u128`s, else worked out in `f64`. A number past the largest float is an error.
//!
//! An [Exact] field is written as `{}` writes it, with the prefix it picks: `"79.99998046875 MHz"`, `"333.[3] kHz"`,
//! `"1000/7919 kHz"`. It reads what a `Fixed` of its unit reads, a repetend in brackets and a fraction too
//! (`"1000/3 kHz"`), always exactly: there are no steps to miss and no storage to pass, so the refusals are another
//! unit, not a number, and a number past what a fraction of `u128`s holds.
//!
//! An [Uncertain] field is its concise form, as `{}` writes and `parse` reads it: `"1.600(7) ks"`, `"6.674
//! 30(15)e-11"`; a `#`, a limit and an asymmetric uncertainty are refused by name.
//!
//! ```
//! # #[cfg(feature = "time")] {
//! use exact_units::{Exact, units::Hertz};
//!
//! #[derive(serde::Serialize, serde::Deserialize)]
//! struct Clock {
//!     #[serde(with = "exact_units::serde::with_unit")]
//!     target: Exact<Hertz>,
//! }
//!
//! let c: Clock = serde_json::from_str(r#"{ "target": "79.99998046875 MHz" }"#).unwrap();
//! assert_eq!(c.target, Exact::new(2_559_999_375, 32));
//! let c: Clock = serde_json::from_str(r#"{ "target": "80000/3 kHz" }"#).unwrap();
//! assert_eq!(serde_json::to_string(&c).unwrap(), r#"{"target":"26.[6] MHz"}"#);
//! let e = serde_json::from_str::<Clock>(r#"{ "target": "24 MV" }"#).err().unwrap();
//! assert!(e.to_string().starts_with(r#""24 MV" is not in Hz (with or without an SI prefix)"#));
//! # }
//! ```
//!
//! ```
//! # #[cfg(feature = "electrical")] {
//! use exact_units::{Fixed, prefix::Milli, units::Volt};
//!
//! #[derive(serde::Serialize, serde::Deserialize)]
//! struct Rail {
//!     #[serde(with = "exact_units::serde::with_unit")]
//!     level: Fixed<Volt, Milli, u16>,
//!     #[serde(with = "exact_units::serde::with_unit::option", default)]
//!     trip: Option<Fixed<Volt, Milli, u16>>,
//! }
//!
//! let r: Rail = serde_json::from_str(r#"{ "level": "3.3 V" }"#).unwrap();
//! assert_eq!(r.level.get(), 3300);
//! assert_eq!(r.trip, None);
//! let r: Rail = serde_json::from_str(r#"{ "level": "3300 mV", "trip": "3.6V" }"#).unwrap();
//! assert_eq!(serde_json::to_string(&r).unwrap(), r#"{"level":"3.3 V","trip":"3.6 V"}"#);
//!
//! let e = serde_json::from_str::<Rail>(r#"{ "level": "3.3005 V" }"#).err().unwrap();
//! assert!(e.to_string().starts_with(r#""3.3005 V" is not a whole number of 1 mV steps; the nearest are 3.3 V and 3.301 V"#));
//! # }
//! ```

use crate::OutOfRange;
use crate::exact::read_text as read_exact;
use crate::fixed::storage::Repr;
use crate::fixed::{Factor, convert, write_number_unit};
use crate::format::number::APPROX;
use crate::text::unit::{TextPrefix, UnitText, prefix_note, prefix_of};
use crate::text::{BufOf, Decimal};
use crate::tree::is_ratio;
use crate::{
    Bounds, Exact, ExactNum, Fixed, FixedScale, ParseExactError, Rounding, Storage, Uncertain, Unit,
};
use ::serde::de::{self, Deserializer, Visitor};
use ::serde::ser::{Error as _, Serializer};
use core::fmt::{self, Write};
use core::marker::PhantomData;

/// Room for the text of any float in any scale: its digits, some 370 zeros around them, and the unit.
type Text = BufOf<512>;

/// A value [with_unit](super::with_unit) writes and reads as text: a [Fixed] (written as `{:#}`, read exactly into
/// its scale and storage), an [Exact] (written as `{}`, with the prefix it picks, read exactly) or an [Uncertain] (its
/// concise form, `"1.600(7) ks"`). Sealed.
pub trait Value: sealed::Sealed + Sized {
    #[doc(hidden)]
    fn write_text<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error>;

    #[doc(hidden)]
    fn read_text<E: de::Error>(s: &str) -> Result<Self, E>;

    #[doc(hidden)]
    fn expecting(f: &mut fmt::Formatter<'_>) -> fmt::Result;
}

mod sealed {
    pub trait Sealed {}

    impl<U, P, T: crate::Storage, B: crate::Bounds<T>> Sealed for crate::Fixed<U, P, T, B> {}

    impl<U, R: crate::ExactNum> Sealed for crate::Exact<U, R> {}

    impl<U, R: crate::ExactNum> Sealed for crate::Uncertain<U, R> {}
}

/// Writes `value` as text with its unit: a [Fixed] as `{:#}` writes it (`"1.5 ms"` is written `"0.0015 s"`), an
/// [Exact] as `{}` does (`"79.99998046875 MHz"`).
pub fn serialize<S: Serializer, V: Value>(value: &V, serializer: S) -> Result<S::Ok, S::Error> {
    value.write_text(serializer)
}

/// Reads text with a unit, exactly into the field's type, or fails saying why.
pub fn deserialize<'de, D: Deserializer<'de>, V: Value>(deserializer: D) -> Result<V, D::Error> {
    deserializer.deserialize_str(TextVisitor(PhantomData))
}

/// [with_unit](super::with_unit) for an `Option<Fixed<..>>` or an `Option<Exact<..>>`: `None` is serde's none
/// (`null`), `Some` the text. Add `#[serde(default)]` for a field that may be left out.
pub mod option {
    use super::{TextVisitor, Value, WithUnit};
    use ::serde::de::{self, Deserializer, Visitor};
    use ::serde::ser::Serializer;
    use core::fmt;
    use core::marker::PhantomData;

    /// `None` as none, `Some` as [serialize](super::serialize) writes it.
    pub fn serialize<S: Serializer, V: Value>(
        value: &Option<V>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        match value {
            Some(v) => serializer.serialize_some(&WithUnit(v)),
            None => serializer.serialize_none(),
        }
    }

    /// None, or text read as [deserialize](super::deserialize) reads it.
    pub fn deserialize<'de, D: Deserializer<'de>, V: Value>(
        deserializer: D,
    ) -> Result<Option<V>, D::Error> {
        deserializer.deserialize_option(OptionVisitor(PhantomData))
    }

    struct OptionVisitor<V>(PhantomData<V>);

    impl<'de, V: Value> Visitor<'de> for OptionVisitor<V> {
        type Value = Option<V>;

        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("none, or ")?;
            TextVisitor::<V>(PhantomData).expecting(f)
        }

        fn visit_none<E: de::Error>(self) -> Result<Self::Value, E> {
            Ok(None)
        }

        fn visit_unit<E: de::Error>(self) -> Result<Self::Value, E> {
            Ok(None)
        }

        fn visit_some<D: Deserializer<'de>>(
            self,
            deserializer: D,
        ) -> Result<Self::Value, D::Error> {
            super::deserialize(deserializer).map(Some)
        }
    }
}

/// A value written as text, for [option] and collections.
struct WithUnit<'a, V>(&'a V);

impl<V: Value> ::serde::Serialize for WithUnit<'_, V> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.0.write_text(serializer)
    }
}

struct TextVisitor<V>(PhantomData<V>);

impl<V: Value> Visitor<'_> for TextVisitor<V> {
    type Value = V;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        V::expecting(f)
    }

    fn visit_str<E: de::Error>(self, s: &str) -> Result<Self::Value, E> {
        V::read_text(s)
    }
}

impl<U: Unit, P: FixedScale, T: Storage, B: Bounds<T>> Value for Fixed<U, P, T, B> {
    fn write_text<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut text = Text::new();
        let written = write!(text, "{self:#}").is_ok();
        let back = read::<U, P, T, B>(text.as_str()).ok();
        if !written || !back.is_some_and(|b| same_bits(b.get(), self.get())) {
            return Err(S::Error::custom(format_args!(
                "{self:?} has no text that reads back as this value: store the plain number"
            )));
        }
        serializer.serialize_str(text.as_str())
    }

    fn read_text<E: de::Error>(s: &str) -> Result<Self, E> {
        read::<U, P, T, B>(s).map_err(|kind| {
            E::custom(TextError::<U, P, T, B> {
                input: s,
                kind,
                _type: PhantomData,
            })
        })
    }

    fn expecting(f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "a number with its unit, like \"1.5{}\"",
            UnitText::<U>(PhantomData)
        )
    }
}

impl<U: Unit, R: ExactNum> Value for Exact<U, R> {
    fn write_text<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }

    fn read_text<E: de::Error>(s: &str) -> Result<Self, E> {
        read_exact::<U, R>(s)
            .map_err(|kind| E::custom(format_args!("{s:?} is {}", ParseExactError::<U>::new(kind))))
    }

    fn expecting(f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "an exact number with its unit, like \"1.5{0}\" or \"1000/3{0}\"",
            UnitText::<U>(PhantomData)
        )
    }
}

impl<U: Unit, R: ExactNum> Value for Uncertain<U, R> {
    fn write_text<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }

    fn read_text<E: de::Error>(s: &str) -> Result<Self, E> {
        s.parse::<Self>()
            .map_err(|e| E::custom(format_args!("{s:?}: {e}")))
    }

    fn expecting(f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "a value with its standard uncertainty and unit, like \"1600(7){}\"",
            UnitText::<U>(PhantomData)
        )
    }
}

/// What went wrong reading `input`.
enum Kind<T> {
    /// Not a number followed by text.
    Form,
    /// The text after the number isn't the unit.
    Unit,
    /// Between two values the field can hold, `None` where that one is past the storage.
    NotWhole(Option<T>, Option<T>),
    /// Marked `≈`, and not the text of exactly one value.
    Approx,
    /// Past the storage.
    Fit,
    /// Outside the bounds.
    Bounds(T),
}

struct TextError<'a, U, P, T, B> {
    input: &'a str,
    kind: Kind<T>,
    _type: PhantomData<(U, P, B)>,
}

impl<U: Unit, P: FixedScale, T: Storage, B: Bounds<T>> fmt::Display for TextError<'_, U, P, T, B> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let input = self.input;
        let unit = UnitText::<U>(PhantomData);
        match self.kind {
            Kind::Form => write!(
                f,
                "{input:?} is not a number with its unit, like \"1.5{unit}\""
            ),
            Kind::Unit if is_ratio(&U::EXPR) => {
                write!(
                    f,
                    "{input:?} is not a ratio: a number, or one with %, ‰, ppm or ppb"
                )
            }
            Kind::Unit => write!(f, "{input:?} is not in{unit} ({})", prefix_note::<U>()),
            Kind::NotWhole(below, above) => {
                write!(f, "{input:?} is not a whole number of ")?;
                write_step::<U, P>(f)?;
                f.write_str(" steps")?;
                match (below, above) {
                    (Some(a), Some(b)) => write!(
                        f,
                        "; the nearest are {:#} and {:#}",
                        fixed::<U, P, T>(a),
                        fixed::<U, P, T>(b)
                    ),
                    (Some(a), None) | (None, Some(a)) => {
                        write!(f, "; the nearest is {:#}", fixed::<U, P, T>(a))
                    }
                    (None, None) => Ok(()),
                }
            }
            Kind::Approx => write!(
                f,
                "{input:?} is approximate, and not the text of exactly one value in "
            )
            .and_then(|()| write_step::<U, P>(f))
            .and_then(|()| f.write_str(" steps")),
            Kind::Fit => {
                write!(f, "{input:?} doesn't fit {} in ", T::NAME)?;
                write_step::<U, P>(f)?;
                f.write_str(" steps")
            }
            Kind::Bounds(v) => write!(f, "{}", OutOfRange::<U, P, T, B>::new(v)),
        }
    }
}

/// `1 ms`, `1·2⁻¹⁵`: one step of `P` in `U`.
fn write_step<U: Unit, P: FixedScale>(f: &mut fmt::Formatter<'_>) -> fmt::Result {
    write_number_unit::<U, P, u8>(1, f)
}

/// `v` for an error message only: it may be NaN, and is never handed out.
fn fixed<U, P, T: Storage>(v: T) -> Fixed<U, P, T> {
    Fixed::new_unchecked(v)
}

/// The same value, bit for bit for a float; every NaN is the same.
fn same_bits<T: Storage>(a: T, b: T) -> bool {
    match (a.to_repr(), b.to_repr()) {
        (Repr::Float(a), Repr::Float(b)) => {
            a.to_bits() == b.to_bits() || (a.is_nan() && b.is_nan())
        }
        (Repr::Int(a), Repr::Int(b)) => a == b,
        _ => false,
    }
}

/// `s` as a value of the field.
fn read<U: Unit, P: FixedScale, T: Storage, B: Bounds<T>>(
    s: &str,
) -> Result<Fixed<U, P, T, B>, Kind<T>> {
    let s = s.trim();
    let (approx, s) = match s.strip_prefix(APPROX) {
        Some(s) => (true, s),
        None => (false, s),
    };
    let v = if let Some((dec, rest)) = Decimal::parse(s) {
        let prefix = prefix_of::<U>(rest.trim()).ok_or(Kind::Unit)?;
        if T::IS_FLOAT {
            let neg = s.starts_with(['-', crate::format::MINUS_SIGN]);
            float::<U, P, T>(dec, neg, prefix, approx)?
        } else {
            steps::<U, P, T>(dec, prefix, approx)?
        }
    } else {
        let (x, rest) = special_float(s).filter(|_| T::IS_FLOAT).ok_or(Kind::Form)?;
        prefix_of::<U>(rest.trim()).ok_or(Kind::Unit)?;
        if approx {
            return Err(Kind::Approx);
        }
        T::from_float(x).ok_or(Kind::Fit)?
    };
    Fixed::try_new(v).map_err(|_| Kind::Bounds(v))
}

/// `inf`, `-infinity`, `NaN` at the start of `s` (any case), for a float storage.
fn special_float(s: &str) -> Option<(f64, &str)> {
    let (neg, t) = match s.as_bytes().first() {
        Some(b'-') => (true, s.get(1..)?),
        Some(b'+') => (false, s.get(1..)?),
        _ => (false, s),
    };
    for (word, x) in [
        ("infinity", f64::INFINITY),
        ("inf", f64::INFINITY),
        ("nan", f64::NAN),
    ] {
        let head = t.get(..word.len());
        if head.is_some_and(|h| h.eq_ignore_ascii_case(word)) {
            let rest = t.get(word.len()..)?;
            return Some((if neg { -x } else { x }, rest));
        }
    }
    None
}

/// The float of steps of `P` in `dec` times `prefix`: the one whose `{:#}` text it is, or without `approx` the nearest
/// one. `neg` is the sign of a zero.
fn float<U: Unit, P: FixedScale, T: Storage>(
    dec: Decimal,
    neg: bool,
    prefix: TextPrefix,
    approx: bool,
) -> Result<T, Kind<T>> {
    if dec.m == 0 {
        if approx {
            return Err(Kind::Approx);
        }
        return T::from_float(if neg { -0.0 } else { 0.0 }).ok_or(Kind::Fit);
    }
    let nearest = nearest::<P, T>(dec, prefix).ok_or(Kind::Fit)?;
    // a power of ten only moves the point of a float's shortest digits: the nearest float is the one written
    if !approx && P::SCALE.as_pow10().is_some() {
        return Ok(nearest);
    }
    let value = dec.times_pow10(prefix.pow10).ok_or(Kind::Fit)?;
    match written_as::<U, P, T>(value, prefix, approx, beside(nearest)) {
        Some(v) => Ok(v),
        None if approx => Err(Kind::Approx),
        None => Ok(nearest),
    }
}

/// The float nearest `dec`, not 0, times `prefix` in steps of `P`; `None` past the largest one.
fn nearest<P: FixedScale, T: Storage>(dec: Decimal, prefix: TextPrefix) -> Option<T> {
    let shift = P::SCALE.as_pow10().filter(|_| prefix.pow2 == 0);
    let v = if let Some(shift) = shift {
        let e = dec
            .e
            .checked_add(prefix.pow10)?
            .checked_sub(i32::from(shift))?;
        parsed::<T>(Decimal { e, ..dec })?
    } else {
        let exact = P::SCALE.to_ratio().and_then(|(num, den)| {
            let f = in_steps(dec, prefix, num, den)?;
            let p = i128::try_from(f.p).ok()?;
            let p = Repr::Int(if dec.neg { p.checked_neg()? } else { p });
            let per = Factor {
                num: 1,
                den: f.q,
                shift: 0,
            };
            convert::<T>(
                p,
                per,
                Some(Rounding::NearestEven),
                crate::Overflow::Checked,
            )
        });
        match exact {
            Some(v) => v,
            None => T::from_float(near_steps::<P>(dec, prefix)?)?,
        }
    };
    match v.to_repr() {
        Repr::Float(x) if x.is_finite() => Some(v),
        _ => None,
    }
}

/// `dec` as the nearest float of `T`, by core's parser, which rounds once; ±∞ past the largest.
fn parsed<T: Storage>(dec: Decimal) -> Option<T> {
    let mut buf = Text::new();
    let sign = if dec.neg { "-" } else { "" };
    write!(buf, "{sign}{}e{}", dec.m, dec.e).ok()?;
    let x = if is_f32::<T>() {
        f64::from(buf.as_str().parse::<f32>().ok()?)
    } else {
        buf.as_str().parse().ok()?
    };
    T::from_float(x)
}

/// Steps of `P` in `dec` times `prefix`, worked out in `f64`: near enough to find the value written as `dec`.
fn near_steps<P: FixedScale>(dec: Decimal, prefix: TextPrefix) -> Option<f64> {
    let x = parsed::<f64>(dec)?;
    Some(prefix.prefix.scale_f64(x) / P::SCALE.checked_to_f64()?)
}

/// Whether the float storage `T` is `f32`, not `f64`.
fn is_f32<T: Storage>() -> bool {
    size_of::<T>() == size_of::<f32>()
}

/// The float `v` and the three on either side of it.
fn beside<T: Storage>(v: T) -> impl Iterator<Item = T> {
    let x = match v.to_repr() {
        Repr::Float(x) => x,
        Repr::Int(_) => f64::NAN,
    };
    let step = |x: f64, up: bool| {
        if is_f32::<T>() {
            #[expect(
                clippy::as_conversions,
                clippy::cast_possible_truncation,
                reason = "x is a value of an f32 storage, so it is an f32"
            )]
            let x = x as f32;
            f64::from(if up { x.next_up() } else { x.next_down() })
        } else if up {
            x.next_up()
        } else {
            x.next_down()
        }
    };
    let side = move |up| {
        core::iter::successors(Some(x), move |&x| Some(step(x, up)))
            .skip(1)
            .take(3)
    };
    core::iter::once(x)
        .chain(side(true))
        .chain(side(false))
        .filter_map(T::from_float)
}

/// The exact number of steps of `P` in `dec` times `prefix`, as `T`; with `approx` the value whose `{:#}` text `dec`
/// is.
fn steps<U: Unit, P: FixedScale, T: Storage>(
    dec: Decimal,
    prefix: TextPrefix,
    approx: bool,
) -> Result<T, Kind<T>> {
    let value = dec.times_pow10(prefix.pow10).ok_or(Kind::Fit)?;
    let sign = |x: u128| {
        let x = i128::try_from(x).ok()?;
        if dec.neg { x.checked_neg() } else { Some(x) }
    };
    let ratio = P::SCALE.to_ratio();
    let exact = ratio.and_then(|(num, den)| in_steps(dec, prefix, num, den));
    if !approx && ratio.is_some() && exact.is_none() {
        // past u128: far too large for any storage, or a fraction of a step far too small to be one
        return Err(if value.e < 0 {
            Kind::NotWhole(None, None)
        } else {
            Kind::Fit
        });
    }
    if let Some(f) = exact.filter(|f| f.q == 1 && !approx) {
        let n = sign(f.p).ok_or(Kind::Fit)?;
        return T::from_int(n).ok_or(Kind::Fit);
    }
    if dec.m == 0 {
        // no steps of any scale, and never approximate
        return if approx { None } else { T::from_int(0) }.ok_or(Kind::Approx);
    }
    // between floor and floor + 1 steps
    let floor = if let Some(f) = exact {
        f.p.checked_div(f.q).ok_or(Kind::Fit)?
    } else {
        // a scale with π or a root, or digits past u128: by f64
        #[expect(
            clippy::as_conversions,
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "the integer below a float of steps, saturating at the end of u128: only a candidate"
        )]
        let n = near_steps::<P>(dec, prefix).ok_or(Kind::Fit)?.abs() as u128;
        n
    };
    if approx {
        let from = floor.saturating_sub(1);
        let found = (from..=floor.saturating_add(2))
            .filter_map(sign)
            .filter_map(T::from_int);
        return written_as::<U, P, T>(value, prefix, true, found).ok_or(Kind::Approx);
    }
    let (a, b) = (sign(floor), floor.checked_add(1).and_then(sign));
    Err(match (a.and_then(T::from_int), b.and_then(T::from_int)) {
        (None, None) => Kind::Fit,
        // the lower value first
        (a, b) if dec.neg => Kind::NotWhole(b, a),
        (a, b) => Kind::NotWhole(a, b),
    })
}

/// The steps of `num / den` in `dec` times `prefix`, `None` past `u128`.
fn in_steps(dec: Decimal, prefix: TextPrefix, num: u128, den: u128) -> Option<Frac> {
    // value · den / num, in lowest terms: the powers first, so the digits of a decimal that is exactly some binary
    // steps (a Q31's 31 digits) cancel before the scale multiplies; the scale first where that overflows
    let e = dec.e.checked_add(prefix.pow10)?;
    let powers = |f: Frac| f.pow(10, e).and_then(|f| f.pow(2, prefix.pow2));
    let scale = |f: Frac| f.mul(den).and_then(|f| f.div(num));
    let m = Frac::of(dec.m);
    powers(m)
        .and_then(scale)
        .or_else(|| scale(m).and_then(powers))
}

/// The one candidate whose `{:#}` text is `value` (in the unit, prefix applied), after a `≈` for `approx`; `None`
/// where no candidate or more than one is written so.
fn written_as<U: Unit, P: FixedScale, T: Storage>(
    value: Decimal,
    prefix: TextPrefix,
    approx: bool,
    candidates: impl Iterator<Item = T>,
) -> Option<T> {
    if prefix.pow2 != 0 {
        return None;
    }
    let mut found = candidates.filter(|&v| writes_value::<U, P, T>(v, value, approx));
    let one = found.next()?;
    found.next().is_none().then_some(one)
}

/// Whether `{:#}` of `v` writes the number `value`, after a `≈` for `approx`.
fn writes_value<U: Unit, P: FixedScale, T: Storage>(v: T, value: Decimal, approx: bool) -> bool {
    let mut buf = Text::new();
    if write!(buf, "{:#}", fixed::<U, P, T>(v)).is_err() {
        return false;
    }
    let (marked, text) = match buf.as_str().strip_prefix(APPROX) {
        Some(text) => (true, text),
        None => (false, buf.as_str()),
    };
    marked == approx && Decimal::parse(text).is_some_and(|(d, _)| d == value)
}

/// A fraction of `u128`s in lowest terms, `q >= 1`.
#[derive(Copy, Clone)]
struct Frac {
    p: u128,
    q: u128,
}

impl Frac {
    fn of(p: u128) -> Frac {
        Frac { p, q: 1 }
    }

    /// `self · n`, `n >= 1`; `None` past `u128`.
    fn mul(self, n: u128) -> Option<Frac> {
        let g = gcd(n, self.q);
        Some(Frac {
            p: self.p.checked_mul(n.checked_div(g)?)?,
            q: self.q.checked_div(g)?,
        })
    }

    /// `self / n`, `n >= 1`; `None` past `u128`.
    fn div(self, n: u128) -> Option<Frac> {
        let g = gcd(n, self.p);
        Some(Frac {
            p: self.p.checked_div(g)?,
            q: self.q.checked_mul(n.checked_div(g)?)?,
        })
    }

    /// `self · base^e`; `None` past `u128`. A zero stays zero for any `e`.
    fn pow(self, base: u128, e: i32) -> Option<Frac> {
        if self.p == 0 {
            return Some(self);
        }
        let mut f = self;
        for _ in 0..e.unsigned_abs() {
            f = if e > 0 { f.mul(base)? } else { f.div(base)? };
        }
        Some(f)
    }
}

/// The greatest common divisor, `gcd(0, n) = n`.
fn gcd(mut a: u128, mut b: u128) -> u128 {
    while let Some(r) = a.checked_rem(b) {
        (a, b) = (b, r);
    }
    a
}
