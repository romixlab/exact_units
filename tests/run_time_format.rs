//! `format`: a value and a unit known at run time written as text (IO-20), with the prefix, digits, minus and width a
//! viewer asks for, and read back by the `Registry` and `str::parse`.
#![cfg(all(
    feature = "std",
    feature = "mechanical",
    feature = "electrical",
    feature = "time",
    feature = "angle"
))]

use exact_units::format::{Digits, FIGURE_SPACE, Format, MINUS_SIGN, Minus, Pad};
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
    assert_eq!(text(Format::new().prefix(Prefix::Milli), 0.0125, &g), "0.0125 g");
    assert_eq!(text(Format::new(), 2500.0, &Symbol("rpm")), "2500 rpm");
}
