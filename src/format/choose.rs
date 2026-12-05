//! The prefix a value is written in: the one that puts its leading digit from 1 to 999, on any unit, its power taken.

use crate::Prefix;
use crate::tree::{
    Node, Tree, is_ratio, lead_policy, lead_power, moved, prefix_allowed, takes_bare_prefix,
};

/// Centi's power of ten: on a power of the metre (`cm²`, `cm³`, `cm⁻¹`) beside the prefixes by thousands.
const CENTI: i8 = -2;

/// The prefixes by thousands a value may take on its first factor, quecto to quetta.
const ENGINEERING: core::ops::RangeInclusive<i8> = -10..=10;

/// The prefix of `unit` for a value whose leading digit is at `10^decade` (`None` for zero, which takes none), as a
/// scale on the whole unit, the [Prefix] [write_unit](crate::tree::write_unit) takes.
///
/// A prefix binds to the unit's first factor and scales the unit by its power: milli on `m²` is `mm²`, 10⁻⁶ m². Of the
/// prefixes by thousands, and centi on a power of the metre, the one that puts the leading digit from 1 to 999;
/// of two that do, the one by thousands (7.4·10⁻⁴ m² is `740 mm²`, not `7.4 cm²`). Where none does, the closest in
/// decades, and on a tie the one that writes a fraction: 0.5 m² is `0.5 m²`, not `5000 cm²`. Only a prefix the unit
/// writes without parentheses counts ([writes_bare]): a first factor that takes none (`kg·m²`, `g_n`, `min`) gets none.
///
/// A ratio takes %, ppm or ppb, the largest that leaves at least 0.1, none from 1 up.
pub(crate) fn choose<'t, E: Tree<'t>>(unit: &E, decade: Option<i32>) -> Prefix {
    let Some(decade) = decade else {
        return Prefix::Unit;
    };
    if is_ratio(unit) {
        return match decade {
            0.. => Prefix::Unit,
            -3.. => Prefix::Centi,
            -7.. => Prefix::Micro,
            _ => Prefix::Nano,
        };
    }
    let (n, metre) = lead_power(unit);
    let centi = (metre && n != 1).then_some(CENTI);
    let mut best = (key(decade, 0, false), Prefix::Unit);
    for inner in ENGINEERING.filter_map(|k| k.checked_mul(3)).chain(centi) {
        let Some(k) = inner.checked_mul(n) else {
            continue;
        };
        let Some(p) = Prefix::from_pow10(k).filter(|p| *p != Prefix::Unit) else {
            continue;
        };
        let key = key(decade, k, inner == CENTI);
        if key < best.0 && writes_bare(p, unit) {
            best = (key, p);
        }
    }
    best.1
}

/// The order of a prefix of `10^k`, the smallest first, for a value whose leading digit is at `10^decade`: how far
/// that digit is from 1 to 999 in decades, centi after a prefix by thousands, and on a tie the fraction.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "decade is within ±2³⁰ (decade's clamp) and k an i8"
)]
fn key(decade: i32, k: i8, centi: bool) -> (i32, bool, bool) {
    let lead = decade - i32::from(k);
    ((-lead).max(lead - 2).max(0), centi, lead > 2)
}

/// Whether `p` on `unit` is written without parentheses and reads back: inside a power (`mm²`), on a quotient
/// (`µS/cm`), or straight before a unit whose first factor takes it (`mV`, `mN·m`, `µSv/h`). A named compound unit
/// whose first factor this crate doesn't name takes one where its scale is a power of ten.
pub(crate) fn writes_bare<'t, E: Tree<'t>>(p: Prefix, unit: &E) -> bool {
    if p == Prefix::Unit {
        return true;
    }
    if !prefix_allowed(p, unit) {
        return false;
    }
    if moved(p, unit).is_some() {
        return true;
    }
    if !p.is_named() || !takes_bare_prefix(unit) {
        return false;
    }
    match unit.node() {
        Some(Node::Named { symbol, scale, .. })
            if symbol.contains(['/', '·']) && lead_policy(symbol).is_none() =>
        {
            scale.and_then(|s| s.as_pow10()).is_some()
        }
        _ => true,
    }
}
