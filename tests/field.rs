//! `format::Field` (IO-25): a number written again and again in one place, so that nothing beside it moves. One test per
//! rule: decimals, prefix, change of prefix, width, a range that grows, zero, no value, a rounded value, the unit.
#![cfg(all(
    feature = "std",
    feature = "mechanical",
    feature = "electrical",
    feature = "time",
    feature = "levels",
    feature = "dimensionless"
))]

use exact_units::format::{Decimals, Field, Held, NoUnit, SignPlace, Value};
use exact_units::tree::Tree;
use exact_units::units::{Ampere, Area, Decibel, Hertz, Meter, Minute, Ratio, Second, Volt, Watt};
use exact_units::{Fraction, Prefix, Unit};

/// Four significant digits, as a lane's scale has.
const LANE: Field = Field::live(Decimals::significant(4));
/// A duration known to 1 µs.
const DURATION: Field = Field::live(Decimals::DownTo { step: -6, most: 3 })
    .sign(SignPlace::WhenNegative)
    .room(5);

/// A text with its spaces made visible: `_` a figure space, `'` a thin space, `,` a punctuation space.
fn seen(text: &impl ToString) -> String {
    text.to_string()
        .replace('\u{2007}', "_")
        .replace('\u{2009}', "'")
        .replace('\u{2008}', ",")
}

/// `x` in the place of `held`, its spaces visible.
fn show<'t, E: Tree<'t>>(f: Field, held: &mut Held, x: impl Into<Value>, unit: &E) -> String {
    seen(&f.show(held, Some(x), unit))
}

/// No value in the place of `held`.
fn none<'t, E: Tree<'t>>(f: Field, held: &mut Held, unit: &E) -> String {
    seen(&f.show(held, None::<f64>, unit))
}

/// `x` alone in a place of its own.
fn alone<'t, E: Tree<'t>>(f: Field, x: impl Into<Value>, unit: &E) -> String {
    show(f, &mut Held::new(), x, unit)
}

fn ranged<'t, E: Tree<'t>>(f: Field, lo: f64, hi: f64, unit: &E) -> Held {
    let mut held = Held::new();
    f.range(&mut held, lo, hi, unit);
    held
}

#[test]
fn decimals_come_from_the_range() {
    let mut a = ranged(LANE, -2.0, 2.0, &Ampere::EXPR);
    assert_eq!(show(LANE, &mut a, 0.012, &Ampere::EXPR), "_0.012 A");
    assert_eq!(show(LANE, &mut a, 1.23456, &Ampere::EXPR), "_1.235 A");
    let mut db = ranged(LANE, -120.0, 0.0, &Decibel::EXPR);
    assert_eq!(show(LANE, &mut db, -9.8, &Decibel::EXPR), "__−9.8 dB");
    assert_eq!(show(LANE, &mut db, -100, &Decibel::EXPR), "−100.0 dB");
    // an end that rounds up to the next decade has that decade's decimals
    let mut up = ranged(LANE, 0.0, 9.9999, &Volt::EXPR);
    assert_eq!(show(LANE, &mut up, 9.9999, &Volt::EXPR), "_10.00 V");
}

#[test]
fn decimals_of_a_narrow_range_come_from_its_step() {
    let mut held = Held::new();
    let two = Field::live(Decimals::significant(2));
    two.range_step(&mut held, (1000.1, 1000.3), 0.2, &NoUnit);
    assert_eq!(show(two, &mut held, 1000.234, &NoUnit), "_1'000.23");
    // the step adds nothing where the ends give more
    two.range_step(&mut held, (0.0, 2.0), 2.0, &NoUnit);
    assert_eq!(show(two, &mut held, 1.25, &NoUnit), "_1.2");
}

#[test]
fn decimals_by_the_step_of_the_source() {
    let watts = Field::live(Decimals::DownTo { step: -3, most: 3 });
    assert_eq!(alone(watts, 0.0123, &Watt::EXPR), "_12 mW");
    assert_eq!(alone(watts, 1.5, &Watt::EXPR), "_1.500 W_");
    assert_eq!(alone(watts, 1.5e3, &Watt::EXPR), "_1.500 kW");
    assert_eq!(alone(watts, 12e-6, &Watt::EXPR), "_12 µW");
}

#[test]
fn decimals_stop_at_thirty() {
    let text = alone(Field::live(Decimals::Places(u8::MAX)), 1, &NoUnit);
    assert_eq!(text, format!("_1.{}", "0".repeat(30)));
}

#[test]
fn one_prefix_for_a_range() {
    let mut khz = ranged(LANE, 0.0, 24e3, &Hertz::EXPR);
    assert_eq!(show(LANE, &mut khz, 991, &Hertz::EXPR), "__0.99 kHz");
    let mut ms = ranged(LANE, 0.0, 2e-3, &Second::EXPR);
    assert_eq!(show(LANE, &mut ms, 998e-6, &Second::EXPR), "_0.998 ms");
    assert_eq!(show(LANE, &mut ms, 1e-3, &Second::EXPR), "_1.000 ms");
    // a value past the range keeps the prefix, and widens the place
    assert_eq!(show(LANE, &mut ms, 1.5, &Second::EXPR), "_1'500.000 ms");
}

#[test]
fn one_prefix_set_by_hand() {
    let mv = LANE.prefix(Prefix::Milli);
    assert_eq!(alone(mv, 12, &Volt::EXPR), "_12'000.000 mV");
    // a prefix the unit doesn't take without parentheses
    assert_eq!(alone(mv, 12, &Area::EXPR), "_12.000 m²");
    // a binary one is exact too
    let kibi = Field::live(Decimals::Places(1)).prefix(Prefix::Kibi);
    assert_eq!(
        alone(kibi, 1536, &exact_units::units::Byte::EXPR),
        "_1.5 KiB"
    );
}

#[test]
fn the_prefix_goes_up_from_1200() {
    let mut held = Held::new();
    let mut at = |s: f64| show(DURATION, &mut held, s, &Second::EXPR);
    assert_eq!(at(998e-6), "_'998 µs");
    assert_eq!(at(1.001e-3), "1'001 µs");
    assert_eq!(at(999e-6), "_'999 µs");
    assert_eq!(at(1.199e-3), "1'199 µs");
    // exactly 1 200, whose float is just below it
    assert_eq!(at(1.2e-3), "1.200 ms");
    assert_eq!(at(1.312e-3), "1.312 ms");
}

#[test]
fn the_prefix_goes_down_under_0_8() {
    let mut held = Held::new();
    let mut at = |s: f64| show(DURATION, &mut held, s, &Second::EXPR);
    assert_eq!(at(2e-3), "2.000 ms");
    assert_eq!(at(1.001e-3), "1.001 ms");
    assert_eq!(at(0.999e-3), "0.999 ms");
    // exactly 0.8 stays
    assert_eq!(at(0.8e-3), "0.800 ms");
    assert_eq!(at(0.799e-3), "_'799 µs");
    // and is not enough to come back
    assert_eq!(at(0.999e-3), "_'999 µs");
}

#[test]
fn the_margin_is_exact_for_a_fraction() {
    let mut held = Held::new();
    let mut at = |n: i128, d: u128| {
        DURATION
            .show(&mut held, Some(Fraction::new(n, d)), &Second::EXPR)
            .unit()
            .to_string()
    };
    assert_eq!(at(1, 1_000_000), "µs");
    assert_eq!(at(1_199_999_999, 1_000_000_000_000), "µs");
    assert_eq!(at(12, 10_000), "ms");
    assert_eq!(at(8, 10_000), "ms");
    assert_eq!(at(799_999_999, 1_000_000_000_000), "µs");
}

#[test]
fn the_margin_holds_for_every_kind_of_prefix() {
    let mut held = Held::new();
    let f = Field::live(Decimals::Places(0));
    let mut at = |x: f64| show(f, &mut held, x, &Meter::EXPR);
    assert_eq!(at(5.0), "_5 m_");
    // several prefixes at once
    assert_eq!(at(5e6), "_5 Mm");
    assert_eq!(at(-5e-9), "−5 nm");
    // a power of ten after the digits, for a unit without prefixes, has the same margin
    let mut held = Held::new();
    let mut at = |x: f64| show(f, &mut held, x, &Minute::EXPR);
    assert_eq!(at(2e6), "_2e6 min");
    assert_eq!(at(0.9e6), "_1e6 min");
    assert_eq!(at(0.7e6), "_700'000 min");
}

#[test]
fn a_range_set_anew_keeps_its_prefix_within_the_margin() {
    let unit = &Volt::EXPR;
    let mut held = ranged(LANE, 0.0, 0.9, unit);
    let prefix = |held: &mut Held| LANE.show(held, Some(0.0), unit).unit().to_string();
    assert_eq!(prefix(&mut held).trim(), "mV");
    LANE.range(&mut held, 0.0, 1.1, unit);
    assert_eq!(prefix(&mut held), "mV");
    LANE.range(&mut held, 0.0, 1.2, unit);
    assert_eq!(prefix(&mut held), "V");
    LANE.range(&mut held, -0.8, 0.0, unit);
    assert_eq!(prefix(&mut held), "V");
    LANE.range(&mut held, -0.79, 0.0, unit);
    assert_eq!(prefix(&mut held), "mV");
}

#[test]
fn a_sign_that_appears_moves_nothing() {
    let mut a = ranged(LANE, 0.0, 2.0, &Ampere::EXPR);
    let up = show(LANE, &mut a, 0.012, &Ampere::EXPR);
    let down = show(LANE, &mut a, -0.012, &Ampere::EXPR);
    assert_eq!((up.as_str(), down.as_str()), ("_0.012 A", "−0.012 A"));
}

#[test]
fn the_place_of_the_sign_as_asked_for() {
    let f = LANE.sign(SignPlace::WhenNegative);
    let mut held = ranged(f, 0.0, 2.0, &Volt::EXPR);
    assert_eq!(show(f, &mut held, 1, &Volt::EXPR), "1.000 V");
    assert_eq!(show(f, &mut held, -1, &Volt::EXPR), "−1.000 V");
    assert_eq!(show(f, &mut held, 1, &Volt::EXPR), "_1.000 V");
    let mut held = ranged(f, -2.0, 2.0, &Volt::EXPR);
    assert_eq!(show(f, &mut held, 1, &Volt::EXPR), "_1.000 V");
    let plus = LANE.sign(SignPlace::Plus);
    let mut held = ranged(plus, -2.0, 2.0, &Volt::EXPR);
    assert_eq!(show(plus, &mut held, 1, &Volt::EXPR), "+1.000 V");
    assert_eq!(show(plus, &mut held, -1, &Volt::EXPR), "−1.000 V");
    assert_eq!(show(plus, &mut held, 0.0001, &Volt::EXPR), "_0.000 V");
    assert_eq!(none(plus, &mut held, &Volt::EXPR), "__,__– V");
}

#[test]
fn the_width_has_the_ranges_integer_digits() {
    let f = Field::live(Decimals::Places(0));
    let mut held = ranged(f, -1000.0, 1000.0, &Decibel::EXPR);
    assert_eq!(show(f, &mut held, -1000, &Decibel::EXPR), "−1'000 dB");
    // a thin space where a longer number has one, so that the widths match in any font
    assert_eq!(show(f, &mut held, 1, &Decibel::EXPR), "__'__1 dB");
    assert_eq!(show(f, &mut held, -100, &Decibel::EXPR), "_'−100 dB");
}

#[test]
fn room_from_the_start() {
    let f = Field::live(Decimals::Places(0)).sign(SignPlace::WhenNegative);
    assert_eq!(alone(f, 7, &Volt::EXPR), "7 V_");
    assert_eq!(alone(f.room(5), 7, &Volt::EXPR), "_'__7 V_");
    // the leftmost place is a digit's, though a thin space's turn
    assert_eq!(alone(f.room(4), 7, &Volt::EXPR), "___7 V_");
}

#[test]
fn a_range_that_grows_only_widens() {
    let unit = &Volt::EXPR;
    let mut held = Held::new();
    LANE.grow(&mut held, 0.0, 2.0, unit);
    assert_eq!(show(LANE, &mut held, 1, unit), "_1.000 V");
    LANE.grow(&mut held, 0.0, 20.0, unit);
    assert_eq!(show(LANE, &mut held, 1, unit), "__1.000 V");
    // a smaller range takes nothing back, not even far under 0.8
    LANE.grow(&mut held, 0.0, 0.002, unit);
    assert_eq!(show(LANE, &mut held, 1, unit), "__1.000 V");
    // a larger prefix, with its decimals, and the width stays
    LANE.grow(&mut held, 0.0, 1200.0, unit);
    assert_eq!(show(LANE, &mut held, 1200, unit), "__1.200 kV");
    // set anew, it is as narrow as the range
    LANE.range(&mut held, 0.0, 2.0, unit);
    assert_eq!(show(LANE, &mut held, 1, unit), "_1.000 V");
}

#[test]
fn a_longer_value_widens_until_the_range_is_set() {
    let unit = &Volt::EXPR;
    let mut held = ranged(LANE, 0.0, 2.0, unit);
    assert_eq!(show(LANE, &mut held, 12, unit), "_12.000 V");
    assert_eq!(show(LANE, &mut held, 1, unit), "__1.000 V");
    assert_eq!(held.number_cells(), 7);
    LANE.range(&mut held, 0.0, 2.0, unit);
    assert_eq!(show(LANE, &mut held, 1, unit), "_1.000 V");
    assert_eq!((held.number_cells(), held.unit_cells()), (6, 1));
}

#[test]
fn zero_has_the_decimals_and_no_sign() {
    let mut a = ranged(LANE, -2.0, 2.0, &Ampere::EXPR);
    assert_eq!(show(LANE, &mut a, 0, &Ampere::EXPR), "_0.000 A");
    assert_eq!(show(LANE, &mut a, -0.0, &Ampere::EXPR), "_0.000 A");
    assert_eq!(show(LANE, &mut a, -0.0002, &Ampere::EXPR), "_0.000 A");
    let tiny = Fraction::new(-1, 1_000_000);
    assert_eq!(show(LANE, &mut a, tiny, &Ampere::EXPR), "_0.000 A");
    // a rounded zero is not a negative number that asks for a place
    let f = LANE.sign(SignPlace::WhenNegative);
    let mut held = ranged(f, 0.0, 2.0, &Volt::EXPR);
    assert_eq!(show(f, &mut held, -0.0002, &Volt::EXPR), "0.000 V");
    // a zero keeps the prefix of the value before it, and none before the first
    let mut held = Held::new();
    assert_eq!(show(DURATION, &mut held, 0, &Second::EXPR), "0.000 s_");
    assert_eq!(show(DURATION, &mut held, 5e-6, &Second::EXPR), "_'__5 µs");
    assert_eq!(show(DURATION, &mut held, 0, &Second::EXPR), "_'__0 µs");
}

#[test]
fn no_value_is_a_dash_in_the_numbers_width() {
    let mut a = ranged(LANE, -2.0, 2.0, &Ampere::EXPR);
    assert_eq!(none(LANE, &mut a, &Ampere::EXPR), "__,__– A");
    assert_eq!(show(LANE, &mut a, f64::NAN, &Ampere::EXPR), "__,__– A");
    assert_eq!(show(LANE, &mut a, -f64::NAN, &Ampere::EXPR), "__,__– A");
    // a sign seen widens every number at once, not each when it comes
    let f = Field::live(Decimals::Places(0)).sign(SignPlace::WhenNegative);
    let mut held = Held::new();
    assert_eq!(show(f, &mut held, 100, &Ampere::EXPR), "100 A_");
    assert_eq!(show(f, &mut held, -1, &Ampere::EXPR), "__−1 A_");
    // before the first value too: the value takes the dash's place
    let mut held = Held::new();
    let volts = Field::live(Decimals::Places(2));
    assert_eq!(none(volts, &mut held, &Volt::EXPR), "__,_– V_");
    assert_eq!(show(volts, &mut held, 1.5, &Volt::EXPR), "_1.50 V_");
    // the prefix stays through it
    let mut held = Held::new();
    show(DURATION, &mut held, 1.1e-5, &Second::EXPR);
    assert_eq!(none(DURATION, &mut held, &Second::EXPR), "_'__– µs");
    assert!(
        !volts
            .show(&mut held, None::<f64>, &Volt::EXPR)
            .number()
            .is_number()
    );
}

#[test]
fn an_infinity_stands_where_the_dash_does() {
    let mut db = ranged(LANE, -120.0, 0.0, &Decibel::EXPR);
    let low = show(LANE, &mut db, f64::NEG_INFINITY, &Decibel::EXPR);
    assert_eq!(low, "___,−∞ dB");
    let high = show(LANE, &mut db, f64::INFINITY, &Decibel::EXPR);
    assert_eq!(high, "____,∞ dB");
    assert_eq!(db.number_cells(), 6);
}

#[test]
fn the_largest_values() {
    let mut a = ranged(LANE, -2.0, 2.0, &Ampere::EXPR);
    let text = show(LANE, &mut a, f64::MAX, &Ampere::EXPR);
    assert!(text.starts_with("_179'769'313'486'231'57"), "{text}");
    assert!(text.ends_with("'000.000 A"), "{text}");
    assert_eq!(a.number_cells(), 1 + 309 + 102 + 4);
    // without a range, a power of ten past the largest prefix
    assert_eq!(alone(LANE, f64::MAX, &Ampere::EXPR), "_179.769e276 QA");
    assert_eq!(alone(LANE, 5e-324, &Ampere::EXPR), "_4.941e−294 qA");
    let most = alone(LANE.prefix(Prefix::Unit), i64::MIN, &Ampere::EXPR);
    assert_eq!(most, "−9'223'372'036'854'775'808.000 A");
    let most = alone(LANE.prefix(Prefix::Unit), u64::MAX, &Ampere::EXPR);
    assert_eq!(most, "_18'446'744'073'709'551'615.000 A");
}

#[test]
fn a_live_number_has_no_mark_for_rounding() {
    let mut a = ranged(LANE, -2.0, 2.0, &Ampere::EXPR);
    assert_eq!(show(LANE, &mut a, 1.99999, &Ampere::EXPR), "_2.000 A");
    // half to even, on the float's exact value
    let one = Field::live(Decimals::Places(1));
    assert_eq!(alone(one, 0.25, &NoUnit), "_0.2");
    assert_eq!(alone(one, 0.35, &NoUnit), "_0.3");
}

#[test]
fn a_still_number_has_the_decimals_it_has() {
    let card = Field::still(Decimals::Places(3));
    assert_eq!(alone(card, 1.2, &Volt::EXPR), "1.2 V");
    assert_eq!(alone(card, 0.0125, &Volt::EXPR), "12.5 mV");
    assert_eq!(alone(card, 1.23456, &Volt::EXPR), "~1.235 V");
    assert_eq!(alone(card, -1.23456, &Volt::EXPR), "~−1.235 V");
    assert_eq!(alone(card, Fraction::new(1, 8), &NoUnit), "0.125");
    assert_eq!(alone(card, Fraction::new(1, 3), &NoUnit), "~0.333");
    assert_eq!(alone(card, 12_345, &NoUnit), "12'345");
    assert_eq!(alone(card, 0, &Volt::EXPR), "0 V");
    assert_eq!(alone(card, -0.0, &Volt::EXPR), "0 V");
    assert_eq!(none(card, &mut Held::new(), &Volt::EXPR), "– V");
    let digits = Field::still(Decimals::significant(3));
    assert_eq!(alone(digits, 0.0123456, &Volt::EXPR), "~12.3 mV");
    assert_eq!(alone(digits, 0.012, &Volt::EXPR), "12 mV");
}

#[test]
fn an_f32_has_its_own_shortest_digits() {
    let card = Field::still(Decimals::Places(3));
    assert_eq!(alone(card, 0.1_f32, &NoUnit), "0.1");
    assert_eq!(alone(card, -0.1_f32, &Volt::EXPR), "−100 mV");
    assert_eq!(alone(card, 1.23456_f32, &Volt::EXPR), "~1.235 V");
    assert_eq!(alone(card, f32::NAN, &Volt::EXPR), "– V");
    assert_eq!(alone(card, f32::NEG_INFINITY, &Volt::EXPR), "−∞ V");
    // in a binary prefix too: 0.1 KiB
    let kibi = card.prefix(Prefix::Kibi);
    let byte = &exact_units::units::Byte::EXPR;
    assert_eq!(alone(kibi, 102.4_f32, byte), "0.1 KiB");
    // the margin: exactly 1 200 and exactly 0.8, though the floats are not
    let mut held = Held::new();
    let mut at = |s: f32| show(DURATION, &mut held, s, &Second::EXPR);
    assert_eq!(at(998e-6), "_'998 µs");
    assert_eq!(at(1.2e-3), "1.200 ms");
    assert_eq!(at(0.8e-3), "0.800 ms");
    // the largest and the smallest
    assert_eq!(alone(LANE, f32::MAX, &Ampere::EXPR), "_340.282e6 QA");
    assert_eq!(alone(card, 1e-45_f32, &Ampere::EXPR), "1e−15 qA");
}

#[test]
fn a_still_prefix_is_the_values_own_or_the_ranges() {
    let card = Field::still(Decimals::Places(3));
    let mut held = Held::new();
    // no margin: what was written before doesn't matter
    assert_eq!(show(card, &mut held, 1.1e-3, &Volt::EXPR), "1.1 mV");
    assert_eq!(
        show(card, &mut held, 900e-6, &Volt::EXPR).trim(),
        "900,_ µV"
    );
    let mut lane = ranged(card, 0.0, 2.0, &Volt::EXPR);
    assert_eq!(show(card, &mut lane, 0.012, &Volt::EXPR), "0.012 V");
}

#[test]
fn still_rows_align_on_the_decimal_mark() {
    let cell = Field::still(Decimals::Places(3)).prefix(Prefix::Unit);
    let rows = [Some(12.5), Some(-3.0), Some(1000.25), None, Some(0.12345)];
    let mut column = Held::new();
    for x in rows {
        cell.measure(&mut column, x, &Volt::EXPR);
    }
    let texts = rows.map(|x| seen(&cell.show(&mut column, x, &Volt::EXPR)));
    assert_eq!(
        texts,
        [
            "___'_12.5__ V",
            "__'__−3,___ V",
            "__1'000.25_ V",
            "___'__–,___ V",
            "__'__~0.123 V",
        ]
        .map(String::from)
    );
}

#[test]
fn the_unit_has_a_place_for_the_prefixes_that_may_come() {
    assert_eq!(alone(DURATION, 1, &Second::EXPR), "1.000 s_");
    assert_eq!(alone(DURATION, 1e-3, &Second::EXPR), "1.000 ms");
    // a ratio's are % and ppm
    let ratio = Field::live(Decimals::Places(0));
    let mut held = Held::new();
    let whole = ratio
        .show(&mut held, Some(1), &Ratio::EXPR)
        .unit()
        .to_string();
    assert_eq!(whole.chars().count(), usize::from(held.unit_cells()));
    // one prefix, one unit
    assert_eq!(
        alone(LANE.prefix(Prefix::Unit), 1, &Second::EXPR),
        "_1.000 s"
    );
    // no unit, no space
    assert_eq!(alone(LANE, 1, &NoUnit), "_1.000");
}

#[test]
fn the_parts_stand_apart() {
    let mut a = ranged(LANE, -2.0, 2.0, &Ampere::EXPR);
    let text = LANE.show(&mut a, Some(0.5), &Ampere::EXPR);
    assert_eq!(seen(text.number()), "_0.500");
    assert_eq!(seen(text.unit()), "A");
    assert!(text.number().is_number());
}
