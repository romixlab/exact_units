//! `format`: a value and a unit known at run time written as text (IO-20), with the prefix, digits, minus and width a
//! viewer asks for, and read back by the `Registry` and `str::parse`.
#![cfg(all(
    feature = "std",
    feature = "mechanical",
    feature = "electrical",
    feature = "time",
    feature = "angle"
))]

use exact_units::format::{Digits, FIGURE_SPACE, Format, MINUS_SIGN, Minus, NoUnit, Pad};
use exact_units::tree::{Node, Tree};
use exact_units::units::{
    self, Acceleration, Area, KinematicViscosity, Meter, MomentOfInertia, StandardGravity, Torque,
    Volt, Volume, VolumetricFlow, Wavenumber,
};
use exact_units::{Exact, Fraction, Prefix, Registry, Unit, UnitExpr};

const FOUR: Format = Format::new().digits(Digits::significant(4));

/// `x` of `unit` in `f`.
fn text<'t, E: Tree<'t>>(f: Format, x: f64, unit: &E) -> String {
    f.value(x, unit).to_string()
}

/// `text` read as an `Exact<U>` by `str::parse` and by the `Registry`: both the same.
fn read<U: Unit>(text: &str) -> Exact<U> {
    let by_parse: Exact<U> = text
        .parse()
        .unwrap_or_else(|e| panic!("{text:?} by str::parse: {e}"));
    let tables = [units::ALL];
    let by_registry: Exact<U> = Registry::new(&tables)
        .parse(text)
        .unwrap_or_else(|e| panic!("{text:?} by the Registry: {e:?}"));
    assert_eq!(by_parse, by_registry, "{text:?}");
    by_parse
}

#[test]
fn powers_take_the_prefix_on_their_first_factor() {
    assert_eq!(text(FOUR, 61.3e-6, &Volume::EXPR), "61.30 cm³");
    assert_eq!(text(FOUR, 740.1e-6, &Area::EXPR), "740.1 mm²");
    assert_eq!(text(FOUR, 2.5e-3, &Area::EXPR), "25.00 cm²");
    assert_eq!(text(FOUR, 0.5, &Area::EXPR), "0.5000 m²");
    assert_eq!(text(FOUR, 5e-3, &Volume::EXPR), "5000 cm³");
    assert_eq!(text(FOUR, 3.2e6, &Area::EXPR), "3.200 km²");
    assert_eq!(text(FOUR, 4.2e-9, &Volume::EXPR), "4.200 mm³");
    assert_eq!(text(FOUR, 2000.0, &Wavenumber::EXPR), "2.000 mm⁻¹");
    assert_eq!(text(FOUR, 0.07, &Meter::EXPR), "70.00 mm");
    // a power of a unit that takes prefixes by thousands
    static V2: UnitExpr = UnitExpr::Pow(<Volt as Unit>::EXPR, 2);
    assert_eq!(text(FOUR, 4e-4, &&V2), "400.0 mV²");
}

#[test]
fn compounds_take_it_on_their_first_factor_or_none() {
    assert_eq!(text(FOUR, 3e-6, &KinematicViscosity::EXPR), "3.000 mm²/s");
    assert_eq!(text(FOUR, 61.3e-6, &VolumetricFlow::EXPR), "61.30 cm³/s");
    assert_eq!(text(FOUR, 0.0125, &Torque::EXPR), "12.50 mN·m");
    assert_eq!(text(FOUR, 0.0125, &Acceleration::EXPR), "12.50 mm/s²");
    // a first factor that takes no prefix: kg already has one, g_n and min take none
    assert_eq!(text(FOUR, 0.0125, &MomentOfInertia::EXPR), "0.01250 kg·m²");
    assert_eq!(text(FOUR, 0.0125, &StandardGravity::EXPR), "0.01250 g_n");
    assert_eq!(text(FOUR, 0.0125, &units::Minute::EXPR), "0.01250 min");
}

#[test]
fn a_value_keeps_its_unit() {
    // cubic metres stay cubic metres; a value in litres takes the litre's prefixes
    assert_eq!(text(Format::new(), 61.3e-6, &Volume::EXPR), "61.3 cm³");
    assert_eq!(text(Format::new(), 0.0613, &units::Litre::EXPR), "61.3 mL");
    // kilograms per cubic metre stay per cubic metre, the prefix on the gram; grams per litre stay per litre
    assert_eq!(
        text(Format::new(), 1.2e-6, &units::Density::EXPR),
        "1.2 mg/m³"
    );
    assert_eq!(text(Format::new(), 0.5, &units::Density::EXPR), "500 g/m³");
    type GramPerLitre = units::Per<units::Gram, units::Litre>;
    assert_eq!(text(Format::new(), 1.2e-3, &GramPerLitre::EXPR), "1.2 mg/L");
}

#[test]
fn negative_and_zero() {
    assert_eq!(text(FOUR, -740.1e-6, &Area::EXPR), "-740.1 mm²");
    assert_eq!(
        text(FOUR.minus(Minus::Sign), -740.1e-6, &Area::EXPR),
        "−740.1 mm²"
    );
    assert_eq!(text(FOUR, 0.0, &Area::EXPR), "0.000 m²");
    assert_eq!(text(Format::new(), 0.0, &Area::EXPR), "0 m²");
    assert_eq!(text(Format::new(), -0.0, &Meter::EXPR), "0 m");
    // a value that rounds to zero has no sign
    let two = Format::new()
        .digits(Digits::Decimals(2))
        .prefix(Prefix::Unit);
    assert_eq!(text(two, -0.001, &Meter::EXPR), "0.00 m");
    assert_eq!(text(two, -0.006, &Meter::EXPR), "-0.01 m");
    // not finite: by name, in the unit itself
    assert_eq!(text(FOUR, f64::NAN, &Meter::EXPR), "NaN m");
    assert_eq!(text(FOUR, f64::NEG_INFINITY, &Meter::EXPR), "-inf m");
}

#[test]
fn significant_digits() {
    assert_eq!(text(FOUR, 1234.56, &Meter::EXPR), "1.235 km");
    // rounds up to the next power of ten and keeps the count
    assert_eq!(text(FOUR, 9.9996, &Meter::EXPR), "10.00 m");
    assert_eq!(text(FOUR, 999.96, &Meter::EXPR), "1.000 km");
    // a tie to even, on the float's exact value: 0.125 and 0.375 are exact, 0.135 is above its decimal
    let two = Format::new()
        .digits(Digits::significant(2))
        .prefix(Prefix::Unit);
    assert_eq!(text(two, 0.125, &Meter::EXPR), "0.12 m");
    assert_eq!(text(two, 0.375, &Meter::EXPR), "0.38 m");
    assert_eq!(text(two, 0.135, &Meter::EXPR), "0.14 m");
    // exact values round exactly
    let third = Fraction::new(1, 3);
    assert_eq!(FOUR.value(third, &Meter::EXPR).to_string(), "333.3 mm");
    assert_eq!(
        Format::new().value(third, &Meter::EXPR).to_string(),
        "333.[3] mm"
    );
    // the formatter's precision is decimals
    assert_eq!(
        format!("{:.1}", Format::new().value(0.0125, &Meter::EXPR)),
        "12.5 mm"
    );
    assert_eq!(
        format!("{:.3}", FOUR.value(third, &Meter::EXPR)),
        "333.333 mm"
    );
}

#[test]
fn one_prefix_over_a_range() {
    let lane = FOUR.over(&Area::EXPR, -2.5e-4, 7.4e-4);
    assert_eq!(lane.prefix_for(1.0, &Area::EXPR), Prefix::Micro);
    assert_eq!(lane.unit(&Area::EXPR).to_string(), "mm²");
    assert_eq!(text(lane, 7.4e-4, &Area::EXPR), "740.0 mm²");
    assert_eq!(text(lane, 3e-8, &Area::EXPR), "0.0 mm²");
    assert_eq!(text(lane, 1.0, &Area::EXPR), "1000000.0 mm²");
    assert_eq!(text(lane, -2.5e-4, &Area::EXPR), "-250.0 mm²");
    // a prefix set by hand wins, and one the unit doesn't take writes the unit itself
    let set = Format::new().prefix(Prefix::Milli);
    assert_eq!(text(set, 0.5, &Meter::EXPR), "500 mm");
    assert_eq!(text(set, 0.5, &units::Minute::EXPR), "0.5 min");
    assert_eq!(set.unit(&units::Minute::EXPR).to_string(), "min");
    // a range of zeros
    let zeros = FOUR.over(&Meter::EXPR, 0.0, 0.0);
    assert_eq!(text(zeros, 0.0, &Meter::EXPR), "0.000 m");
}

#[test]
fn fixed_width_with_figure_spaces() {
    let s = FIGURE_SPACE;
    let lane = Format::new()
        .digits(Digits::significant(3))
        .minus(Minus::Sign)
        .width(0, Pad::FigureSpace)
        .over(&Area::EXPR, -5e-4, 5e-4);
    assert_eq!(text(lane, 4e-4, &Area::EXPR), format!("{s}400 mm²"));
    assert_eq!(text(lane, -7.4e-5, &Area::EXPR), format!("{s}−74 mm²"));
    assert_eq!(text(lane, 5e-6, &Area::EXPR), format!("{s}{s}{s}5 mm²"));
    assert_eq!(text(lane, 0.0, &Area::EXPR), format!("{s}{s}{s}0 mm²"));
    // every value is as wide as the others
    for x in [4e-4, -7.4e-5, 5e-6, 0.0, -5e-4] {
        assert_eq!(text(lane, x, &Area::EXPR).chars().count(), 8, "{x}");
    }
    // zeros after the sign, and the + flag in the sign's slot
    let zeros = Format::new()
        .digits(Digits::Decimals(2))
        .width(3, Pad::Zero)
        .prefix(Prefix::Unit);
    assert_eq!(text(zeros, -5.0, &Volt::EXPR), "-005.00 V");
    assert_eq!(text(zeros, 5.0, &Volt::EXPR), format!("{s}005.00 V"));
    assert_eq!(format!("{:+}", zeros.value(5.0, &Volt::EXPR)), "+005.00 V");
    // a value with more digits takes the room it needs
    assert_eq!(text(zeros, 12345.0, &Volt::EXPR), format!("{s}12345.00 V"));
}

#[test]
fn the_formatters_flags_apply_to_the_field() {
    let f = Format::new();
    assert_eq!(format!("{:>10}", f.value(0.07, &Meter::EXPR)), "     70 mm");
    assert_eq!(
        format!("{:<10}|", f.value(-0.07, &Meter::EXPR)),
        "-70 mm    |"
    );
    assert_eq!(format!("{:+}", f.value(0.07, &Meter::EXPR)), "+70 mm");
    assert_eq!(format!("{:08}", f.value(-0.07, &Meter::EXPR)), "-0070 mm");
}

#[test]
fn units_known_at_run_time() {
    let tables = [units::ALL];
    let registry = Registry::new(&tables);
    let unit = registry.parse_unit("m²/s", None).expect("a unit");
    assert_eq!(text(FOUR, 3e-6, &unit), "3.000 mm²/s");
    let unit = registry.parse_unit("N·m", None).expect("a unit");
    assert_eq!(text(FOUR, 0.0125, &unit), "12.50 mN·m");
    let unit = registry.parse_unit("m³", None).expect("a unit");
    assert_eq!(text(FOUR, 61.3e-6, &unit), "61.30 cm³");
    // one taken from units::ALL by its symbol
    let volt = units::ALL
        .iter()
        .find(|e| e.def().is_some_and(|d| d.names.symbol == "V"))
        .expect("the volt");
    assert_eq!(text(FOUR, 0.0125, volt), "12.50 mV");
}

/// Every text these formats write reads back by `str::parse` and by the `Registry`, figure spaces and U+2212 too:
/// with every digit as the same value, rounded as a value that writes the same text again.
#[test]
fn printed_forms_read_back() {
    let formats = [
        Format::new(),
        FOUR,
        FOUR.minus(Minus::Sign),
        Format::new()
            .digits(Digits::Decimals(1))
            .width(4, Pad::FigureSpace)
            .minus(Minus::Sign),
        Format::new()
            .digits(Digits::Decimals(2))
            .width(3, Pad::Zero),
        FOUR.over(&Area::EXPR, -1e-3, 1e-3),
    ];
    let values = [
        Fraction::new(7401, 10_000_000),
        Fraction::new(-613, 10_000_000),
        Fraction::new(25, 10_000),
        Fraction::new(1, 2),
        Fraction::new(-3_200_000, 1),
        Fraction::new(1, 3),
        Fraction::int(0),
    ];
    for f in formats {
        for x in values {
            let area = f.value(x, &Area::EXPR).to_string();
            let back = read::<Area>(&area).get();
            let volume = f.value(x, &Volume::EXPR).to_string();
            let back_volume = read::<Volume>(&volume).get();
            if f == Format::new() {
                assert_eq!(back, x, "{area:?}");
                assert_eq!(back_volume, x, "{volume:?}");
            } else {
                assert_eq!(f.value(back, &Area::EXPR).to_string(), area, "{x:?}");
                assert_eq!(
                    f.value(back_volume, &Volume::EXPR).to_string(),
                    volume,
                    "{x:?}"
                );
            }
        }
    }
    // floats: the shortest decimal reads back as the same float
    for x in [61.3e-6, -740.1e-6, 1e-12, 0.1 + 0.2] {
        let written = text(Format::new(), x, &Volume::EXPR);
        assert_eq!(read::<Volume>(&written).to_f64(), x, "{written:?}");
    }
    let minus = format!("{MINUS_SIGN}740.1 mm²");
    assert_eq!(read::<Area>(&minus), Exact::new(-7401, 10_000_000));
}

/// `Exact`'s `{}` is this formatter with every digit: the same text, and the formatter's flags.
#[test]
fn exact_writes_through_the_format() {
    let x = Exact::<Area>::new(-7401, 10_000_000);
    assert_eq!(
        x.to_string(),
        Format::new().value(x.get(), &Area::EXPR).to_string()
    );
    assert_eq!(format!("{x:>13}"), "   -740.1 mm²");
    assert_eq!(format!("{x:.0}"), "-740 mm²");
    assert_eq!(format!("{x:#}"), "-0.0007401 m²");
}

/// A bare dimension names its coherent unit: a named one without a quantity of its own, else the product of base
/// units, of the same dimension for every unit of `units::ALL`, and the value reads back in it.
#[test]
fn a_dimension_names_its_coherent_unit() {
    use exact_units::tree::dim;
    let tables = [units::ALL];
    let registry = Registry::new(&tables);
    let symbol = |d| registry.coherent(d).map(|u| u.to_string());
    assert_eq!(symbol(<units::Newton as Unit>::DIM).as_deref(), Some("N"));
    assert_eq!(symbol(<Volt as Unit>::DIM).as_deref(), Some("V"));
    // kinds of their own never stand for a bare dimension
    assert_eq!(symbol(<units::Gray as Unit>::DIM).as_deref(), Some("m²/s²"));
    assert_eq!(
        symbol(<units::Becquerel as Unit>::DIM).as_deref(),
        Some("s⁻¹")
    );
    for e in units::ALL {
        let Some(want) = dim(e) else { continue };
        let Some(unit) = registry.coherent(want) else {
            continue;
        };
        assert!(
            unit.dim().is_some_and(|d| d.same(want)),
            "{unit} for {want}"
        );
        assert_eq!(unit.scale(), Some(exact_units::Magnitude::ONE), "{unit}");
    }
    let unit = registry
        .coherent(<Torque as Unit>::DIM)
        .expect("a torque's unit");
    let written = text(FOUR, 0.0125, &unit);
    assert_eq!(written, "12.50 mN·m");
    assert_eq!(read::<Torque>(&written), Exact::new(125, 10_000));
}

/// A unit known by its symbol only, as a viewer keeps a symbol it can't read.
#[derive(Copy, Clone)]
struct Symbol(&'static str);

impl<'a> Tree<'a> for Symbol {
    fn node(&self) -> Option<Node<'a, Self>> {
        Some(Node::Named {
            crate_name: None,
            name: self.0,
            symbol: self.0,
            names: None,
            dim: None,
            scale: None,
        })
    }
}

/// A unit known by its symbol only takes no prefix: nothing says which it takes, and `g` of standard gravity
/// would read as milligrams.
#[test]
fn a_symbol_alone_takes_no_prefix() {
    let g = Symbol("g");
    assert_eq!(text(Format::new(), 0.0125, &g), "0.0125 g");
    assert_eq!(Format::new().prefix_for(0.0125, &g), Prefix::Unit);
    assert_eq!(
        text(Format::new().prefix(Prefix::Milli), 0.0125, &g),
        "0.0125 g"
    );
    assert_eq!(text(Format::new(), 2500.0, &Symbol("rpm")), "2500 rpm");
}

/// A number alone, in the prefix, digits and width chosen for its unit, for a column under a head with the unit.
#[test]
fn a_number_alone_in_its_units_prefix() {
    let column = FOUR.over(&Area::EXPR, 0.0, 5e-4);
    assert_eq!(column.unit(&Area::EXPR).to_string(), "mm²");
    assert_eq!(column.number(4e-4, &Area::EXPR).to_string(), "400.0");
    assert_eq!(column.number(-7.4e-5, &Area::EXPR).to_string(), "-74.0");
    assert_eq!(column.number(f64::NAN, &Area::EXPR).to_string(), "NaN");
    // per value, the prefix the value would take
    assert_eq!(FOUR.number(61.3e-6, &Volume::EXPR).to_string(), "61.30");
    // a fixed width keeps its digits in place without the unit too
    let s = FIGURE_SPACE;
    let lane = FOUR.width(0, Pad::FigureSpace).over(&Area::EXPR, 0.0, 5e-4);
    assert_eq!(
        lane.number(5e-6, &Area::EXPR).to_string(),
        format!("{s}{s}{s}5.0")
    );
    assert_eq!(
        lane.number(5e-6, &Area::EXPR).to_string().trim(),
        lane.value(5e-6, &Area::EXPR)
            .to_string()
            .trim()
            .trim_end_matches(" mm²")
    );
}

/// A value without a unit: plain from 0.001 to under a million, else a power of ten by thousands after its digits.
#[test]
fn no_unit_writes_a_power_of_ten_out_of_range() {
    let three = Format::new()
        .digits(Digits::significant(3))
        .minus(Minus::Sign);
    let t = |f: Format, x: f64| f.value(x, &NoUnit).to_string();
    assert_eq!(t(three, 0.561_033_4), "0.561");
    assert_eq!(t(three, 0.012_345), "0.0123");
    assert_eq!(t(three, -4.0123e-7), "−401e−9");
    assert_eq!(t(three, 1_234_567.0), "1.23e6");
    assert_eq!(t(three, 999_999.0), "1.00e6", "rounds up to a million");
    assert_eq!(t(three, 123_456.0), "123000");
    assert_eq!(t(three, 0.0), "0.00");
    assert_eq!(t(three, -0.0), "0.00");
    assert_eq!(t(Format::new(), 5.61e-7), "561e-9");
    assert_eq!(t(Format::new(), -5.61e-7), "-561e-9");
    assert_eq!(t(three, f64::NEG_INFINITY), "−inf");
    assert_eq!(three.exponent_for(5.61e-7, &NoUnit), -9);
    assert_eq!(three.exponent_for(0.5, &NoUnit), 0);
    assert_eq!(three.prefix_for(5.61e-7, &NoUnit), Prefix::Unit);
    assert_eq!(three.unit(&NoUnit).to_string(), "");
    // no prefix, by hand or chosen
    assert_eq!(
        t(Format::new().prefix(Prefix::Milli), 0.0125),
        "0.0125",
        "no prefix on no unit"
    );
    // over a range: the power of the larger end for every value, a zero without one
    let lane = three.over(&NoUnit, -5e-7, 5e-7);
    assert_eq!(t(lane, -4.0123e-7), "−401e−9");
    assert_eq!(t(lane, 2e-9), "2e−9");
    assert_eq!(t(lane, 2e-10), "0", "a zero has no power of ten");
    assert_eq!(lane.number(-4.0123e-7, &NoUnit).to_string(), "−401e−9");
    let wide = three.over(&NoUnit, 0.0, 25_000.0);
    assert_eq!(t(wide, 1234.6), "1235");
    assert_eq!(t(three.over(&NoUnit, 0.0, 2.5e6), 1_234_567.0), "1.23e6");
    // exact: a decimal that ends takes the power of ten, a repetend none
    let exact = |x: Fraction| Format::new().value(x, &NoUnit).to_string();
    assert_eq!(exact(Fraction::new(561, 1_000_000_000)), "561e-9");
    assert_eq!(
        Format::new().exponent_for(Fraction::new(1, 3_000_000_000), &NoUnit),
        0
    );
    assert_eq!(exact(Fraction::new(1, 3)), "0.[3]");
}

/// A unit that takes no prefix writes a power of ten where no prefix would put the leading digit from 0.001 to under a
/// million, as a value without a unit does; a prefix set by hand, and a typed value's `{}`, write none.
#[test]
fn a_unit_without_prefixes_writes_a_power_of_ten_out_of_range() {
    let sign = Format::new().minus(Minus::Sign);
    let degree = units::Degree::EXPR;
    let minute = units::Minute::EXPR;
    assert_eq!(text(sign, 1e-6, &degree), "1e−6 °");
    assert_eq!(text(Format::new(), 1e-6, &degree), "1e-6 °");
    assert_eq!(text(sign, -2.5e-7, &degree), "−250e−9 °");
    assert_eq!(text(sign, 0.0125, &degree), "0.0125 °");
    assert_eq!(text(sign, 2.5e7, &minute), "25e6 min");
    assert_eq!(text(sign, 0.001, &minute), "0.001 min");
    assert_eq!(text(sign, 1e-9, &MomentOfInertia::EXPR), "1e−9 kg·m²");
    assert_eq!(text(sign, 1e-9, &StandardGravity::EXPR), "1e−9 g_n");
    assert_eq!(text(sign, 1e-9, &Symbol("rpm")), "1e−9 rpm");
    // a unit with prefixes takes the prefix instead
    assert_eq!(text(sign, 1e-9, &Meter::EXPR), "1 nm");
    // over a range of noise: every value in the larger end's power, no long decimal
    let noise = Format::new()
        .digits(Digits::significant(3))
        .minus(Minus::Sign)
        .over(&degree, -1e-7, 1e-7);
    assert_eq!(text(noise, -2.39e-8, &degree), "−24e−9 °");
    assert_eq!(text(noise, 1e-7, &degree), "100e−9 °");
    assert_eq!(text(noise, 0.0, &degree), "0 °");
    assert_eq!(noise.unit(&degree).to_string(), "°");
    assert_eq!(noise.exponent_for(1.0, &degree), -9);
    // set by hand: as it is
    let unit = Format::new().prefix(Prefix::Unit);
    assert_eq!(text(unit, 1e-9, &minute), "0.000000001 min");
    assert_eq!(
        Exact::<units::Minute>::new(1, 1_000_000_000).to_string(),
        "0.000000001 min"
    );
    // it reads back
    assert_eq!(
        read::<units::Minute>(&text(Format::new(), 1e-9, &minute)),
        Exact::new(1, 1_000_000_000)
    );
    assert_eq!(
        read::<units::Minute>(&text(sign, -2.5e-7, &minute)),
        Exact::new(-25, 100_000_000)
    );
    assert_eq!(
        read::<units::Minute>(&text(sign, 2.5e7, &minute)),
        Exact::new(25_000_000, 1)
    );
}

/// Over a range with a step, at least the decimals the step needs: neighbouring values read apart.
#[test]
fn decimals_from_a_step() {
    let three = Format::new().digits(Digits::significant(3));
    let t = |f: Format, x: f64| f.value(x, &NoUnit).to_string();
    // a narrow range far from zero: its ends alone write every sample alike
    assert_eq!(t(three.over(&NoUnit, 1000.1, 1000.3), 1000.2344), "1000");
    let span = three.over_step(&NoUnit, 1000.1, 1000.3, 0.2);
    assert_eq!(t(span, 1000.2344), "1000.234");
    assert_eq!(t(span, 1000.1), "1000.100");
    // in a unit, the prefix of the larger end
    let volts = three.over_step(&Volt::EXPR, 1000.1, 1000.3, 0.2);
    assert_eq!(text(volts, 1000.2344, &Volt::EXPR), "1.000234 kV");
    // a range through zero spans its larger end: the step adds nothing
    for (lo, hi) in [(-12.0, 12.0), (0.0, 5.0), (-5e-4, 5e-4)] {
        assert_eq!(
            three.over_step(&Area::EXPR, lo, hi, hi - lo),
            three.over(&Area::EXPR, lo, hi),
            "{lo} to {hi}"
        );
    }
    // ticks a quarter apart with one digit: each reads apart from its neighbours
    let ticks =
        Format::new()
            .digits(Digits::significant(1))
            .over_step(&Meter::EXPR, 0.0, 1.0, 0.25);
    let labels: Vec<String> = [0.0, 0.25, 0.5, 0.75, 1.0]
        .iter()
        .map(|&x| ticks.number(x, &Meter::EXPR).to_string())
        .collect();
    assert_eq!(labels, ["0.0", "0.2", "0.5", "0.8", "1.0"]);
    // a step in a power of ten after the digits counts from it
    let tiny = three.over_step(&NoUnit, 1.0001e-7, 1.0003e-7, 2e-12);
    assert_eq!(t(tiny, 1.00023e-7), "100.02300e-9");
    // other digits stay as they are
    let two = Format::new().digits(Digits::Decimals(2));
    assert_eq!(
        two.over_step(&Volt::EXPR, 1000.1, 1000.3, 0.2),
        two.over(&Volt::EXPR, 1000.1, 1000.3)
    );
}

#[test]
fn getters_after_new() {
    let f = Format::new();
    assert_eq!(f.digit_choice(), Digits::All);
    assert_eq!(f.decimals(), None);
    assert_eq!(f.fixed_prefix(), None);
}

#[test]
fn getters_after_digits() {
    let f = Format::new().digits(Digits::Decimals(2));
    assert_eq!(f.digit_choice(), Digits::Decimals(2));
    assert_eq!(f.decimals(), Some(2));
    assert_eq!(f.fixed_prefix(), None);
    assert_eq!(FOUR.digit_choice(), Digits::significant(4));
    assert_eq!(FOUR.decimals(), None);
    // a prefix set by hand is held as set, also where the unit doesn't take it
    let by_hand = f.prefix(Prefix::Milli);
    assert_eq!(by_hand.fixed_prefix(), Some(Prefix::Milli));
    assert_eq!(by_hand.prefix_for(1.0, &Area::EXPR), Prefix::Unit);
    assert_eq!(
        by_hand.over(&Area::EXPR, 0.0, 1.0).fixed_prefix(),
        Some(Prefix::Unit)
    );
}

#[test]
fn getters_after_over() {
    let f = FOUR.over(&Volt::EXPR, 0.0, 0.05);
    assert_eq!(f.digit_choice(), Digits::Decimals(2));
    assert_eq!(f.decimals(), Some(2));
    assert_eq!(f.fixed_prefix(), Some(Prefix::Milli));
    assert_eq!(f.value(0.0125, &Volt::EXPR).to_string(), "12.50 mV");

    let all = Format::new().over(&Volt::EXPR, 0.0, 0.05);
    assert_eq!(all.digit_choice(), Digits::All);
    assert_eq!(all.decimals(), None);
    assert_eq!(all.fixed_prefix(), Some(Prefix::Milli));
}

#[test]
fn getters_after_over_step() {
    let f = FOUR.over_step(&Volt::EXPR, 0.0, 0.05, 2e-6);
    assert_eq!(f.digit_choice(), Digits::Decimals(6));
    assert_eq!(f.decimals(), Some(6));
    assert_eq!(f.fixed_prefix(), Some(Prefix::Milli));
    assert_eq!(f.value(0.0125, &Volt::EXPR).to_string(), "12.500000 mV");
}

/// A readable format: each value in the unit and prefix with the fewest decimals, read back by the `Registry` as the
/// same value (`str::parse` of an `Exact<Second>` reads `s` and its prefixes only).
fn readable<U: Unit>(x: i64) -> String {
    let shown = Format::new().readable().value(x, &U::EXPR).to_string();
    let tables = [units::ALL];
    let back: Exact<U> = Registry::new(&tables)
        .parse(&shown)
        .unwrap_or_else(|e| panic!("{shown:?} by the Registry: {e:?}"));
    assert_eq!(back, Exact::<U>::int(i128::from(x)), "{shown}");
    shown
}

#[test]
fn a_readable_time_from_a_minute_up_takes_min_h_or_d() {
    let shown: Vec<String> = [
        59,
        60,
        65,
        90,
        120,
        300,
        600,
        1_000,
        1_800,
        3_600,
        5_400,
        86_400,
        315_360_000,
    ]
    .into_iter()
    .map(readable::<units::Second>)
    .collect();
    assert_eq!(
        shown,
        [
            "59 s", "1 min", "65 s", "90 s", "2 min", "5 min", "10 min", "1000 s", "30 min", "1 h",
            "90 min", "1 d", "3650 d"
        ]
    );
    let f = Format::new().readable();
    assert_eq!(
        f.value(0.25, &units::Second::EXPR).to_string(),
        "250 ms",
        "below a minute as before"
    );
    assert_eq!(f.value(-7_200, &units::Second::EXPR).to_string(), "-2 h");
    assert_eq!(f.value(0, &units::Second::EXPR).to_string(), "0 s");
    assert_eq!(
        f.prefix(Prefix::Kilo)
            .value(3_600, &units::Second::EXPR)
            .to_string(),
        "3.6 ks",
        "a prefix set by hand"
    );
    assert_eq!(
        Format::new().value(3_600, &units::Second::EXPR).to_string(),
        "3.6 ks",
        "only when asked for"
    );
}

#[test]
fn a_readable_time_keeps_the_format_s_digits_and_width() {
    let f = Format::new().readable().digits(Digits::Decimals(1));
    assert_eq!(f.value(5_400, &units::Second::EXPR).to_string(), "90.0 min");
    assert_eq!(
        format!(
            "{:>8}",
            Format::new().readable().value(600, &units::Second::EXPR)
        ),
        "  10 min"
    );
}

#[cfg(feature = "information")]
#[test]
fn a_readable_size_takes_a_binary_prefix_where_it_is_whole() {
    let shown: Vec<String> = [
        1_000,
        1_024,
        1_500,
        4_096,
        65_536,
        1_048_576,
        2_048_000,
        8_589_934_592,
        68_719_476_736,
    ]
    .into_iter()
    .map(readable::<units::Byte>)
    .collect();
    assert_eq!(
        shown,
        [
            "1 kB", "1 KiB", "1.5 kB", "4 KiB", "64 KiB", "1 MiB", "2.048 MB", "8 GiB", "64 GiB"
        ]
    );
    let rate = units::BytePerSecond::EXPR;
    assert_eq!(
        Format::new().readable().value(16_384, &rate).to_string(),
        "16 KiB/s"
    );
    assert_eq!(
        Format::new()
            .readable()
            .value(4_096, &Volt::EXPR)
            .to_string(),
        "4.096 kV",
        "no binary prefix on a volt"
    );
}

#[test]
fn an_f32_has_its_own_shortest_digits() {
    let f = Format::new();
    assert_eq!(f.value(0.1_f32, &NoUnit).to_string(), "0.1");
    assert_eq!(f.value(0.0125_f32, &Meter::EXPR).to_string(), "12.5 mm");
    assert_eq!(f.value(f32::INFINITY, &Meter::EXPR).to_string(), "inf m");
    assert_eq!(f.value(-f32::NAN, &Meter::EXPR).to_string(), "NaN m");
    // rounded digits are of the float's exact value, 0.100000001490116…
    let ten = f.digits(Digits::Decimals(10));
    assert_eq!(ten.value(0.1_f32, &NoUnit).to_string(), "0.1000000015");
}
