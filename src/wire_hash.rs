//! The wire hashes of the types whose meaning is in a marker: a unit, a step, bounds, an origin (IO-27).
//!
//! shrink_wrap's derive hashes a type from its fields. A [Fixed] has one, its number, so the same bytes in mV and in V
//! would look like one type. The impls here add what the markers say, as values and not as names: `Pow10<-3>` is
//! `Milli`. Bounds declared outside this crate and [OneOf](crate::OneOf) have no hash until they get an impl.

use crate::codec::{Codec, Coded};
use crate::niche::{Clipped, Niched, Niches, Rails, RawValue};
use crate::{
    Bounds, Complex, ComplexStorage, Dim, DimWire, Finite, Fixed, FixedScale, MagnitudeOf,
    MarkerId, MaybeNan, Origin, Point, QuantityRef, Range, RangeDec, RangeU64, Saturating, Scaled,
    Storage, SystemRef, Unbounded, Unit, UnitExpr, Unlimited, Wrapping,
};
#[cfg(feature = "counting")]
use crate::{Index, IndexFrom1, Seq, UnsignedStorage};
pub(crate) use shrink_wrap::wire_hash::{WireHash, mix, named};

/// A number as a part of a hash.
#[expect(
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "const fn: From is not const on stable; both halves of the bits go in"
)]
pub(crate) const fn int(x: i128) -> Option<u64> {
    mix(Some(x as u64), Some((x >> 64) as u64))
}

/// Who a marker is.
const fn id(id: MarkerId<'_>) -> Option<u64> {
    mix(named(id.crate_name), named(id.name))
}

/// The unit's tree, a named unit by its id and its factor to SI.
const fn unit(expr: &UnitExpr) -> Option<u64> {
    match expr {
        UnitExpr::Named(def) => mix(mix(named("Named"), id(def.id)), def.scale.hash_of_value()),
        UnitExpr::Mul(a, b) => mix(mix(named("Mul"), unit(a)), unit(b)),
        UnitExpr::Div(a, b) => mix(mix(named("Div"), unit(a)), unit(b)),
        #[expect(
            clippy::as_conversions,
            reason = "const fn: From is not const on stable"
        )]
        UnitExpr::Pow(a, n) => mix(mix(named("Pow"), unit(a)), int(*n as i128)),
        UnitExpr::Sqrt(a) => mix(named("Sqrt"), unit(a)),
    }
}

impl<U: Unit, P: FixedScale, T: Storage + WireHash<L>, B: Bounds<T> + WireHash<L>, L> WireHash<L>
    for Fixed<U, P, T, B>
{
    const WIRE_HASH: Option<u64> = mix(
        mix(
            mix(mix(named("Fixed"), unit(U::EXPR)), P::SCALE.hash_of_value()),
            T::WIRE_HASH,
        ),
        B::WIRE_HASH,
    );
}

impl<U: Unit, P: FixedScale, T: ComplexStorage + WireHash<L>, B: Unlimited<T> + WireHash<L>, L>
    WireHash<L> for Complex<U, P, T, B>
{
    const WIRE_HASH: Option<u64> = mix(
        named("Complex"),
        <Fixed<U, P, T, B> as WireHash<L>>::WIRE_HASH,
    );
}

#[cfg(feature = "counting")]
impl<Of: Unit, T: UnsignedStorage + WireHash<L>, B: Bounds<T> + WireHash<L>, L> WireHash<L>
    for Index<Of, T, B>
{
    const WIRE_HASH: Option<u64> = mix(
        mix(mix(named("Index"), unit(Of::EXPR)), T::WIRE_HASH),
        B::WIRE_HASH,
    );
}

#[cfg(feature = "counting")]
impl<Of: Unit, T: UnsignedStorage + WireHash<L>, B: Bounds<T> + WireHash<L>, L> WireHash<L>
    for IndexFrom1<Of, T, B>
{
    const WIRE_HASH: Option<u64> = mix(
        named("IndexFrom1"),
        <Index<Of, T, B> as WireHash<L>>::WIRE_HASH,
    );
}

#[cfg(feature = "counting")]
impl<Of: Unit, T: UnsignedStorage + WireHash<L>, L> WireHash<L> for Seq<Of, T> {
    const WIRE_HASH: Option<u64> = mix(mix(named("Seq"), unit(Of::EXPR)), T::WIRE_HASH);
}

impl<U: Unit, T: WireHash<L>, L> WireHash<L> for Scaled<U, T> {
    const WIRE_HASH: Option<u64> = mix(mix(named("Scaled"), unit(U::EXPR)), T::WIRE_HASH);
}

impl<U: Unit, L> WireHash<L> for MagnitudeOf<U> {
    const WIRE_HASH: Option<u64> = mix(named("MagnitudeOf"), unit(U::EXPR));
}

impl<O: Origin, F: WireHash<L>, L> WireHash<L> for Point<O, F> {
    const WIRE_HASH: Option<u64> = {
        let offset = match O::OFFSET.magnitude() {
            Some(m) => m.hash_of_value(),
            None => named("0"),
        };
        let below = if O::OFFSET.is_negative() { "-" } else { "+" };
        mix(
            mix(mix(mix(named("Point"), id(O::ID)), named(below)), offset),
            F::WIRE_HASH,
        )
    };
}

impl<V: RawValue<Raw = T> + WireHash<L>, N: Niches<T>, T: Storage, L> WireHash<L>
    for Niched<V, N, T>
{
    #[expect(clippy::indexing_slicing, reason = "i < CODES.len(), the loop bound")]
    const WIRE_HASH: Option<u64> = {
        let mut hash = mix(named("Niched"), V::WIRE_HASH);
        let mut i = 0;
        while i < N::CODES.len() {
            hash = mix(mix(hash, int(N::CODES[i].0)), int(N::CODES[i].1));
            i += 1;
        }
        hash
    };
}

impl<V: WireHash<L>, R: Rails, L> WireHash<L> for Clipped<V, R> {
    #[expect(
        clippy::as_conversions,
        reason = "const fn: From is not const on stable"
    )]
    const WIRE_HASH: Option<u64> = mix(
        mix(mix(named("Clipped"), V::WIRE_HASH), Some(R::LOW as u64)),
        Some(R::HIGH as u64),
    );
}

impl<C: Codec<Linear = V, Raw = T>, V, T: Storage + WireHash<L>, L> WireHash<L> for Coded<C, V, T> {
    const WIRE_HASH: Option<u64> = mix(
        mix(
            mix(mix(named("Coded"), id(C::DEF.id)), int(C::DEF.codes.low)),
            int(C::DEF.codes.high),
        ),
        T::WIRE_HASH,
    );
}

/// The bytes of a [DimWire].
impl<L> WireHash<L> for Dim<'_> {
    const WIRE_HASH: Option<u64> = mix(named("Dim"), <DimWire<'_> as WireHash<L>>::WIRE_HASH);
}

/// The bytes of a [MarkerId].
impl<L> WireHash<L> for SystemRef<'_> {
    const WIRE_HASH: Option<u64> =
        mix(named("SystemRef"), <MarkerId<'_> as WireHash<L>>::WIRE_HASH);
}

/// The bytes of a [MarkerId].
impl<L> WireHash<L> for QuantityRef<'_> {
    const WIRE_HASH: Option<u64> = mix(
        named("QuantityRef"),
        <MarkerId<'_> as WireHash<L>>::WIRE_HASH,
    );
}

/// Bounds told apart by their name alone.
macro_rules! by_name {
    ($($ty:ident)*) => {
        $(impl<L> WireHash<L> for $ty {
            const WIRE_HASH: Option<u64> = named(stringify!($ty));
        })*
    };
}

by_name!(Unbounded Wrapping Saturating MaybeNan Finite);

#[expect(clippy::as_conversions, reason = "const: From is not const on stable")]
impl<const MIN: i64, const MAX: i64, L> WireHash<L> for Range<MIN, MAX> {
    const WIRE_HASH: Option<u64> = mix(mix(named("Range"), int(MIN as i128)), int(MAX as i128));
}

#[expect(clippy::as_conversions, reason = "const: From is not const on stable")]
impl<const MIN: u64, const MAX: u64, L> WireHash<L> for RangeU64<MIN, MAX> {
    const WIRE_HASH: Option<u64> = mix(mix(named("RangeU64"), int(MIN as i128)), int(MAX as i128));
}

#[expect(clippy::as_conversions, reason = "const: From is not const on stable")]
impl<const MIN: i64, const MAX: i64, const EXP: i8, L> WireHash<L> for RangeDec<MIN, MAX, EXP> {
    const WIRE_HASH: Option<u64> = mix(
        mix(mix(named("RangeDec"), int(MIN as i128)), int(MAX as i128)),
        int(EXP as i128),
    );
}
