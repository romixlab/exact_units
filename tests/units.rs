//! Marker units of the angle, information and counting groups, and prefix names.
#![cfg(all(feature = "std", feature = "quantities"))]

use exact_units::units::{self, Per};
use exact_units::{MarkerId, Prefix, Unit};
#[cfg(feature = "shrink_wrap")]
use shrink_wrap::prelude::*;

/// rad, bit and distinguished bases are dimensions of their own (STD-60): bytes never turn into a ratio, an angular
/// velocity is not a frequency, and a count per thing times the thing is the count.
#[test]
fn angle_information_counting() {
    let byte = <units::Byte as Unit>::DIM;
    assert_eq!(byte, <units::Bit as Unit>::DIM);
    assert_eq!(byte.to_string(), "bit");
    assert!(!byte.same(<units::Ratio as Unit>::DIM));
    assert!(!byte.same(<units::Radian as Unit>::DIM));
    assert_eq!(<units::Byte as Unit>::EXPR.factor(), 8.0);
    assert_eq!(<units::Nibble as Unit>::EXPR.factor(), 4.0);
    assert_eq!(<units::Halfword as Unit>::EXPR.factor(), 16.0);
    assert_eq!(<units::Word as Unit>::EXPR.factor(), 32.0);
    assert_eq!(<units::Doubleword as Unit>::EXPR.factor(), 64.0);
    assert_eq!(<units::Doubleword as Unit>::DIM, byte);
    assert!(!<units::AngularVelocity as Unit>::DIM.same(<units::Hertz as Unit>::DIM));
    assert!(
        <units::AngularVelocity as Unit>::DIM
            .strip(MarkerId::RADIAN)
            .same(<units::Hertz as Unit>::DIM)
    );
    assert!(
        <units::Torque as Unit>::DIM
            .strip(MarkerId::RADIAN)
            .same(<units::Joule as Unit>::DIM)
    );
    assert!(!<units::Torque as Unit>::DIM.same(<units::Joule as Unit>::DIM));
    assert_eq!(<units::AngularVelocity as Unit>::DIM.to_string(), "s⁻¹·rad");
    assert!(!<units::Sample as Unit>::DIM.same(<units::Packet as Unit>::DIM));
    for (a, b) in [
        (<units::Line as Unit>::DIM, <units::Row as Unit>::DIM),
        (<units::Record as Unit>::DIM, <units::Entry as Unit>::DIM),
        (<units::Line as Unit>::DIM, <units::Item as Unit>::DIM),
    ] {
        assert!(!a.same(b));
    }
    assert!(!<units::Sample as Unit>::DIM.is_one());
    let per_sample = <Per<units::Byte, units::Sample> as Unit>::DIM;
    assert_eq!(per_sample.to_string(), "bit·Sample⁻¹");
    assert!(
        per_sample
            .checked_mul(&<units::Sample as Unit>::DIM)
            .unwrap()
            .same(byte)
    );
    let rate = <Per<units::Sample, units::Second> as Unit>::DIM;
    assert!(!rate.same(<units::Hertz as Unit>::DIM));
    assert!(
        rate.checked_mul(&<units::Second as Unit>::DIM)
            .unwrap()
            .same(<units::Sample as Unit>::DIM)
    );
}

#[test]
fn prefix_names() {
    for prefix in Prefix::ALL {
        #[cfg(feature = "shrink_wrap")]
        {
            let bytes = prefix.to_ww_bytes_owned().unwrap();
            let back = Prefix::from_ww_bytes_owned(&bytes).unwrap();
            assert_eq!(back, prefix);
        }
        assert_eq!(Prefix::from_name(prefix.name()), Some(prefix));
        assert_eq!(format!("{prefix:?}"), prefix.name());
    }
    assert_eq!(Prefix::from_name("Milli"), Some(Prefix::Milli));
    assert_eq!(Prefix::from_name("milli"), None);
}

/// Quantities that share a dimension (UNIT-2, UNIT-8): a quotient keeps what cancelled, a product is derived, and Ω
/// and S are kinds of their own.
#[test]
fn quantities_of_markers() {
    use exact_units::quantities::{Conductance, Resistance};
    use exact_units::{Exact, Fixed, LevelForm, QuantityExpr, prefix::One};
    use units::{Ampere, Decibel, Ohm, Ratio, Siemens, Times, Volt, Watt};

    let volt = <Volt as Unit>::DIM;
    assert_eq!(
        <Per<Volt, Volt> as Unit>::QUANTITY,
        QuantityExpr::RatioOf(volt)
    );
    assert_eq!(<Per<Volt, Volt> as Unit>::DIM, <Ratio as Unit>::DIM);
    let no = |a: QuantityExpr<'_>, b: QuantityExpr<'_>| a.same(b, &()) == Some(false);
    assert!(no(
        <Per<Volt, Volt> as Unit>::QUANTITY,
        <Per<Ampere, Ampere> as Unit>::QUANTITY
    ));
    assert!(no(
        <Per<Volt, Volt> as Unit>::QUANTITY,
        <Ratio as Unit>::QUANTITY
    ));
    assert_eq!(<Ohm as Unit>::QUANTITY, QuantityExpr::of::<Resistance>());
    assert_eq!(
        <Siemens as Unit>::QUANTITY,
        QuantityExpr::of::<Conductance>()
    );
    let ohm = <Ohm as Unit>::DIM;
    assert_eq!(
        <Per<Volt, Ampere> as Unit>::QUANTITY,
        QuantityExpr::Derived(ohm)
    );
    assert_eq!(
        <Times<Per<Volt, Volt>, Volt> as Unit>::QUANTITY,
        QuantityExpr::Derived(volt)
    );
    assert_eq!(
        <Times<Per<Volt, Volt>, Per<Volt, Volt>> as Unit>::QUANTITY,
        QuantityExpr::RatioOf(volt)
    );
    assert_eq!(
        <Per<Ohm, Ratio> as Unit>::QUANTITY,
        QuantityExpr::of::<Resistance>()
    );
    assert_eq!(
        <Per<Watt, Watt> as Unit>::QUANTITY.level_form(),
        Some(LevelForm::Power)
    );
    assert_eq!(
        <Per<Ampere, Ampere> as Unit>::QUANTITY.level_form(),
        Some(LevelForm::RootPower)
    );

    // the named steps keep the number
    let g = Fixed::<Per<Volt, Volt>, One, i16>::new(-3);
    assert_eq!(g.as_ratio().get(), -3);
    assert_eq!(g.as_ratio().as_gain::<Volt>(), g);
    let gm = Fixed::<Per<Ampere, Volt>, One, f32>::bounded(0.02);
    assert_eq!(gm.as_conductance().as_transconductance(), gm);
    let r = Fixed::<Ohm, One, u8>::new(50);
    assert_eq!(r.as_transimpedance().as_resistance(), r);
    // and an Exact's, as a Fixed's
    let q = (Exact::<Volt>::new(3, 2) / Exact::<Volt>::int(-2)).unwrap();
    assert_eq!(q.as_ratio(), Exact::<Ratio>::new(-3, 4));
    assert_eq!(q.as_ratio().as_gain::<Volt>(), q);
    // scaled by a ratio keeps the unit, refusing what doesn't fit
    let v = Exact::<Volt>::new(3, 2);
    assert_eq!(v.scaled(Exact::new(2, 3)), Some(Exact::int(1)));
    assert_eq!(
        (v * Exact::<Ratio>::new(2, 3)).unwrap().convert::<Volt>(),
        Some(Exact::int(1))
    );
    assert_eq!(
        Exact::<Volt>::int(i128::MAX).scaled(Exact::int(i128::MAX)),
        None
    );

    // decibels by kind: 20·lg for V/V and A/A, 10·lg for W/W, as a level in dB
    let db = |x: Option<Fixed<Decibel, One, f64>>, y: f64| (x.unwrap().get() - y).abs() < 1e-12;
    assert!(db(
        Fixed::<Per<Volt, Volt>, One, f64>::bounded(2.0).to_db(),
        20.0 * 2f64.log10()
    ));
    assert!(db(
        Fixed::<Per<Watt, Watt>, One, f64>::bounded(2.0).to_db(),
        10.0 * 2f64.log10()
    ));
    assert!(db(
        Fixed::<Per<Ampere, Ampere>, One, f64>::bounded(0.5).to_db(),
        -20.0 * 2f64.log10()
    ));
    assert_eq!(
        Fixed::<Per<Volt, Volt>, One, f64>::bounded(-1.0).to_db(),
        None
    );
    let back = Fixed::<Per<Watt, Watt>, One, f64>::from_db(-3.0)
        .unwrap()
        .get();
    assert!((back - 10f64.powf(-0.3)).abs() < 1e-12);
}

/// Minutes, hours, days and weeks are exact scales of the second: they convert both ways where the count is whole.
#[test]
fn time_units() {
    use exact_units::prefix::{Milli, One};
    use exact_units::{Days, Fixed, Hours, Minutes, Secs};

    let s = <units::Second as Unit>::DIM;
    assert_eq!(<units::Minute as Unit>::DIM, s);
    assert_eq!(<units::Week as Unit>::DIM, s);
    assert_eq!(<units::Minute as Unit>::EXPR.factor(), 60.0);
    assert_eq!(<units::Hour as Unit>::EXPR.factor(), 3600.0);
    assert_eq!(<units::Day as Unit>::EXPR.factor(), 86_400.0);
    assert_eq!(<units::Week as Unit>::EXPR.factor(), 604_800.0);
    assert!(units::by_name("Hour").is_some());

    assert_eq!(
        Hours::new(2u32).convert::<units::Second, One, u32>(),
        Some(Secs::new(7200))
    );
    assert_eq!(
        Days::new(1u32).convert::<units::Second, Milli, u32>(),
        Some(Fixed::new(86_400_000))
    );
    assert_eq!(
        Fixed::<units::Week, One, u8>::new(2).convert::<units::Day, One, u8>(),
        Some(Days::new(14))
    );
    assert_eq!(
        Secs::new(5400u32).convert::<units::Minute, One, u16>(),
        Some(Minutes::new(90))
    );
    // 90 min is not a whole number of hours
    assert_eq!(Minutes::new(90u16).convert::<units::Hour, One, u16>(), None);
    assert_eq!(Hours::new(36u16).to_string(), "36 h");
    assert_eq!(Minutes::new(5u8).to_string(), "5 min");
}

/// The hour's charge and energy are exact scales of the coulomb and the joule, 3600 each, and convert both ways where
/// the count is whole.
#[test]
fn ampere_hours_and_watt_hours() {
    use exact_units::Fixed;
    use exact_units::prefix::{Kilo, Mega, Milli, One};
    use units::{Ampere, AmpereHour, Coulomb, Hour, Joule, Times, Watt, WattHour};

    assert_eq!(<AmpereHour as Unit>::DIM, <Coulomb as Unit>::DIM);
    assert_eq!(<WattHour as Unit>::DIM, <Joule as Unit>::DIM);

    let cell = Fixed::<AmpereHour, Milli, u32>::new(3000);
    assert_eq!(cell.to_string(), "3000 mAh");
    assert_eq!(
        cell.convert::<Coulomb, One, u32>(),
        Some(Fixed::new(10_800))
    );
    assert_eq!(
        Fixed::<Coulomb, One, u32>::new(3600).convert::<AmpereHour, One, u32>(),
        Some(Fixed::new(1))
    );
    // 1 C is 1/3600 Ah: not a whole number of mAh
    assert_eq!(
        Fixed::<Coulomb, One, u32>::new(1).convert::<AmpereHour, Milli, u32>(),
        None
    );

    let meter = Fixed::<WattHour, Kilo, u32>::new(5);
    assert_eq!(meter.to_string(), "5 kWh");
    assert_eq!(meter.convert::<Joule, Mega, u32>(), Some(Fixed::new(18)));
    assert_eq!(
        Fixed::<Joule, Kilo, u32>::new(36).convert::<WattHour, One, u32>(),
        Some(Fixed::new(10))
    );

    // the product by its parts is the same amount
    assert_eq!(
        Fixed::<Times<Watt, Hour>, One, u32>::new(7).convert::<WattHour, One, u32>(),
        Some(Fixed::new(7))
    );
    assert_eq!(
        Fixed::<Times<Ampere, Hour>, One, u32>::new(7).convert::<AmpereHour, One, u32>(),
        Some(Fixed::new(7))
    );
}

/// The derived units of SI Brochure tables 5 and 6 and their everyday scales: each is the dimension of the product or
/// quotient it is named for, converts from it where both are plain, and keeps its kind where a named marker shares
/// its dimension.
#[test]
fn derived_units() {
    use exact_units::Dim;
    use units::{
        Ampere, AngularAcceleration, AngularMomentum, AngularVelocity, Area, Candela,
        ChargeDensity, Conductivity, Coulomb, CurrentDensity, Density, DynamicViscosity,
        ElectricDisplacement, ElectricFieldStrength, EnergyDensity, Entropy, Exposure, Farad, Gram,
        GramPerCubicCentimeter, GramPerMole, Gray, GrayPerSecond, HeatCapacity, HeatFluxDensity,
        HeatTransferCoefficient, Henry, Irradiance, Joule, Kelvin, KinematicViscosity, Lumen,
        LuminousEfficacy, MagneticFieldStrength, MassFlow, Meter, Molality, MolarConcentration,
        MolarEnergy, MolarHeatCapacity, MolarMass, Mole, MolePerLitre, MomentOfInertia, Momentum,
        Newton, Nit, Ohm, Pascal, Permeability, Permittivity, PowerDensity, Radiance,
        RadiantIntensity, Resistivity, Second, Siemens, Sievert, SievertPerHour,
        SpecificHeatCapacity, SpecificVolume, Steradian, SurfaceDensity, SurfaceTension,
        ThermalConductance, ThermalConductivity, ThermalResistance, Times, Torque, Volt, Volume,
        Watt, Wavenumber,
    };

    fn dim<U: Unit>() -> Dim<'static> {
        U::DIM
    }
    // each named marker has the dimension of what it is named for
    macro_rules! same {
        ($($named:ty = $built:ty;)*) => {$(
            assert_eq!(dim::<$named>(), dim::<$built>(), stringify!($named = $built));
        )*};
    }
    same! {
        Area = Times<Meter, Meter>;
        Volume = Times<Area, Meter>;
        Wavenumber = Per<units::Ratio, Meter>;
        Density = Per<Gram, Volume>;
        GramPerCubicCentimeter = Density;
        SurfaceDensity = Per<Gram, Area>;
        SpecificVolume = Per<Volume, Gram>;
        MassFlow = Per<Gram, Second>;
        Momentum = Times<Newton, Second>;
        AngularMomentum = Times<Torque, Second>;
        AngularMomentum = Times<MomentOfInertia, AngularVelocity>;
        Torque = Times<MomentOfInertia, AngularAcceleration>;
        Joule = Times<MomentOfInertia, Times<AngularVelocity, AngularVelocity>>;
        SurfaceTension = Per<Newton, Meter>;
        DynamicViscosity = Times<Pascal, Second>;
        KinematicViscosity = Per<DynamicViscosity, Density>;
        EnergyDensity = Per<Joule, Volume>;
        PowerDensity = Per<Watt, Volume>;
        ElectricFieldStrength = Per<Volt, Meter>;
        MagneticFieldStrength = Per<Ampere, Meter>;
        CurrentDensity = Per<Ampere, Area>;
        ChargeDensity = Per<Coulomb, Volume>;
        ElectricDisplacement = Per<Coulomb, Area>;
        Permittivity = Per<Farad, Meter>;
        Permeability = Per<Henry, Meter>;
        Resistivity = Times<Ohm, Meter>;
        Conductivity = Per<Siemens, Meter>;
        HeatFluxDensity = Per<Watt, Area>;
        HeatCapacity = Per<Joule, Kelvin>;
        Entropy = Per<Joule, Kelvin>;
        SpecificHeatCapacity = Per<HeatCapacity, Gram>;
        ThermalConductivity = Per<Watt, Times<Meter, Kelvin>>;
        ThermalConductance = Per<Watt, Kelvin>;
        ThermalResistance = Per<Kelvin, Watt>;
        HeatTransferCoefficient = Per<Watt, Times<Area, Kelvin>>;
        MolarConcentration = Per<Mole, Volume>;
        MolePerLitre = MolarConcentration;
        Molality = Per<Mole, Gram>;
        MolarMass = Per<Gram, Mole>;
        GramPerMole = MolarMass;
        MolarEnergy = Per<Joule, Mole>;
        MolarHeatCapacity = Per<Joule, Times<Mole, Kelvin>>;
        Nit = Per<Candela, Area>;
        LuminousEfficacy = Per<Lumen, Watt>;
        Irradiance = Per<Watt, Area>;
        RadiantIntensity = Per<Watt, Steradian>;
    }
    assert_eq!(dim::<Radiance>(), dim::<Per<RadiantIntensity, Area>>());
    assert_eq!(dim::<Exposure>(), dim::<Per<Coulomb, Gram>>());
    assert_eq!(dim::<GrayPerSecond>(), dim::<Per<Gray, Second>>());
    assert_eq!(dim::<SievertPerHour>(), dim::<Per<Sievert, Second>>());
    // a moment of inertia is per rad², so it is no plain kg·m²; an angular momentum is no J·s
    assert!(!dim::<MomentOfInertia>().same(dim::<Times<Gram, Area>>()));
    assert!(!dim::<AngularMomentum>().same(dim::<Times<Joule, Second>>()));
    // a K/W times a W is a temperature rise
    assert_eq!(dim::<Times<ThermalResistance, Watt>>(), dim::<Kelvin>());
}

/// The derived units measure their dimension's quantity but for two, `Of` aliases over a compound, and the related
/// ones convert exactly.
#[test]
fn derived_quantities_and_conversions() {
    use exact_units::prefix::{Kilo, Micro, Milli, One};
    use exact_units::{Fixed, QuantityExpr, quantities};
    use units::{
        Acceleration, Area, Candela, Density, EnergyDensity, Entropy, GramPerCubicCentimeter,
        GramPerMole, HeatCapacity, HeatFluxDensity, Irradiance, Joule, Kelvin, MolarConcentration,
        MolarMass, MolePerLitre, Nit, Resistivity, Second, Speed, ThermalResistance, Volume, Watt,
    };

    // quantities: derived but for the two that share a named marker's dimension
    assert_eq!(
        <EnergyDensity as Unit>::QUANTITY,
        QuantityExpr::of::<quantities::EnergyDensity>()
    );
    assert_eq!(
        <Entropy as Unit>::QUANTITY,
        QuantityExpr::of::<quantities::Entropy>()
    );
    for (q, d) in [
        (<Irradiance as Unit>::QUANTITY, <Irradiance as Unit>::DIM),
        (
            <HeatFluxDensity as Unit>::QUANTITY,
            <HeatFluxDensity as Unit>::DIM,
        ),
        (
            <HeatCapacity as Unit>::QUANTITY,
            <HeatCapacity as Unit>::DIM,
        ),
        (
            <ThermalResistance as Unit>::QUANTITY,
            <ThermalResistance as Unit>::DIM,
        ),
        (<Resistivity as Unit>::QUANTITY, <Resistivity as Unit>::DIM),
        (<Nit as Unit>::QUANTITY, <Nit as Unit>::DIM),
    ] {
        assert_eq!(q, QuantityExpr::Derived(d));
    }

    // conversions between the related ones, exact
    assert_eq!(
        Fixed::<MolePerLitre, Milli, u32>::new(150).convert::<MolarConcentration, One, u32>(),
        Some(Fixed::new(150))
    );
    assert_eq!(
        Fixed::<MolarConcentration, One, u32>::new(2500).convert::<MolePerLitre, One, u32>(),
        None
    );
    assert_eq!(
        Fixed::<MolarConcentration, One, u32>::new(2000).convert::<MolePerLitre, One, u32>(),
        Some(Fixed::new(2))
    );
    assert_eq!(
        Fixed::<GramPerCubicCentimeter, Milli, u32>::new(998).convert::<Density, One, u32>(),
        Some(Fixed::new(998))
    );
    assert_eq!(
        Fixed::<GramPerMole, Milli, u32>::new(18015).convert::<MolarMass, Micro, u32>(),
        Some(Fixed::new(18015))
    );
    assert_eq!(
        Fixed::<Irradiance, One, u16>::new(1000).convert::<HeatFluxDensity, One, u16>(),
        Some(Fixed::new(1000))
    );
    assert_eq!(
        Fixed::<Per<Watt, Area>, Kilo, u16>::new(1).convert::<Irradiance, One, u16>(),
        Some(Fixed::new(1000))
    );
    assert_eq!(
        Fixed::<Per<Candela, Area>, One, u16>::new(500).convert::<Nit, One, u16>(),
        Some(Fixed::new(500))
    );
    assert_eq!(
        Fixed::<Per<Kelvin, Watt>, Milli, u16>::new(2500).convert::<ThermalResistance, One, f32>(),
        Some(Fixed::<_, _, f32>::bounded(2.5))
    );
    assert_eq!(
        Fixed::<Per<Speed, Acceleration>, One, u8>::new(3).convert::<Second, One, u8>(),
        Some(Fixed::new(3))
    );
    assert_eq!(
        Fixed::<Per<Joule, Volume>, One, u8>::new(7)
            .as_energy_density()
            .as_joule_per_volume(),
        Fixed::new(7)
    );
    assert_eq!(
        Fixed::<Per<Joule, Kelvin>, One, u8>::new(7)
            .as_entropy()
            .as_heat_capacity(),
        Fixed::new(7)
    );
}

/// Every derived unit is found by its name.
#[test]
fn derived_names() {
    for name in [
        "Area",
        "Volume",
        "Wavenumber",
        "Density",
        "GramPerCubicCentimeter",
        "SurfaceDensity",
        "SpecificVolume",
        "MassFlow",
        "Momentum",
        "AngularMomentum",
        "MomentOfInertia",
        "SurfaceTension",
        "DynamicViscosity",
        "KinematicViscosity",
        "PowerDensity",
        "ElectricFieldStrength",
        "MagneticFieldStrength",
        "CurrentDensity",
        "ChargeDensity",
        "ElectricDisplacement",
        "Permittivity",
        "Permeability",
        "Resistivity",
        "Conductivity",
        "HeatFluxDensity",
        "HeatCapacity",
        "SpecificHeatCapacity",
        "ThermalConductivity",
        "ThermalConductance",
        "ThermalResistance",
        "HeatTransferCoefficient",
        "MolarConcentration",
        "MolePerLitre",
        "Molality",
        "MolarMass",
        "GramPerMole",
        "MolarEnergy",
        "MolarHeatCapacity",
        "Nit",
        "LuminousEfficacy",
        "Irradiance",
        "RadiantIntensity",
        "Radiance",
        "CoulombPerKilogram",
        "GrayPerSecond",
        "SievertPerHour",
    ] {
        assert!(units::by_name(name).is_some(), "{name}");
    }
    let aliases = |name| match units::by_name(name) {
        Some(exact_units::UnitExpr::Named(def)) => def.names.aliases().collect::<Vec<_>>(),
        _ => panic!("{name} is no named unit"),
    };
    assert_eq!(aliases("Nit"), ["nit", "nt"]);
    assert_eq!(aliases("Volt"), [""; 0]);
}

/// A symbol of the units the crate names reads one way: the customary units and the nuclear ones take none of the SI's
/// nor of each other's.
#[cfg(feature = "customary")]
#[test]
fn customary_symbols_are_apart_from_the_others() {
    use exact_units::UnitExpr;
    let names = |table: &'static [&'static UnitExpr]| {
        table.iter().filter_map(|e| match e {
            UnitExpr::Named(def) => Some((def.names.symbol, def.id.name)),
            _ => None,
        })
    };
    let shared: Vec<_> = names(units::CUSTOMARY)
        .flat_map(|(s, a)| {
            names(units::ALL)
                .filter(move |(t, _)| s == *t)
                .map(move |(_, b)| (s, a, b))
        })
        .collect();
    assert_eq!(shared, []);
}

/// Every nuclear symbol of its own reads in `q!`.
#[cfg(all(feature = "q", feature = "nuclear"))]
#[test]
fn nuclear_symbols_read() {
    use exact_units::prefix::One;
    use exact_units::{Fixed, q};
    assert_eq!(Fixed::<units::Curie, One, i32>::new(5), q!(5 Ci));
    assert_eq!(Fixed::<units::Dalton, One, i32>::new(5), q!(5 Da));
    assert_eq!(Fixed::<units::Roentgen, One, i32>::new(5), q!(5 R));
    assert_eq!(Fixed::<units::Barn, One, i32>::new(5), q!(5 b));
    assert_eq!(Fixed::<units::Rem, One, i32>::new(5), q!(5 rem));
}

/// "cd" is the candela alone and "rd" the rad, with the cord ("cord") and the rods ("rod") on too.
#[cfg(all(
    feature = "q",
    feature = "customary",
    feature = "nuclear",
    feature = "photometric"
))]
#[test]
fn cd_and_rd_read_one_way() {
    use exact_units::prefix::One;
    use exact_units::{Fixed, q};
    assert_eq!(Fixed::<units::Candela, One, i32>::new(5), q!(5 cd));
    assert_eq!(Fixed::<units::Rad, One, i32>::new(5), q!(5 rd));
    assert_eq!(Fixed::<units::Cord, One, i32>::new(5), q!(5 cord));
    assert_eq!(Fixed::<units::Cord, One, i32>::new(5).to_string(), "5 cord");
    assert_eq!(
        Fixed::<units::RodInternational, One, i32>::new(5).to_string(),
        "5 rod"
    );
}

/// No two named units share a symbol but the pairs that are one unit of two quantities (SI Brochure table 6 lists each
/// pair on one line): W/m² of heat flux and irradiance; m²·s⁻² of absorbed and equivalent dose differ in their
/// symbols. A loss shares its gain's symbol (dB, Np): their dimensions tell them apart, and so do the bel's and the
/// byte's B. Entropy, energy density, a damping ratio and a quality factor are no named units but quantities of
/// one (`Of<Entropy, HeatCapacity>`), so they share no line here.
#[test]
fn symbols_are_unique_but_for_shared_units() {
    use exact_units::UnitExpr;
    let named: Vec<(&str, &str)> = units::ALL
        .iter()
        .filter_map(|e| match e {
            UnitExpr::Named(def) => Some((def.id.name, def.names.symbol)),
            _ => None,
        })
        .collect();
    let mut shared = Vec::new();
    for (i, (a, sa)) in named.iter().enumerate() {
        for (b, sb) in named.iter().skip(i + 1) {
            if sa == sb {
                shared.push((*a, *b));
            }
        }
    }
    assert_eq!(
        shared,
        [
            #[cfg(feature = "levels")]
            ("Neper", "NeperLoss"),
            #[cfg(feature = "levels")]
            ("Decibel", "DecibelLoss"),
            #[cfg(all(feature = "levels", feature = "information"))]
            ("Bel", "Byte"),
            ("HeatFluxDensity", "Irradiance"),
        ]
    );
}

/// A prefix goes straight before a symbol whose first factor is plain (`mm/s`, `mN·m`), and on the whole of one whose
/// first factor has an exponent or a prefix (`m³/kg`) and none moves inside: `mm³/kg` would be 10⁻⁹ m³/kg, not 10⁻³;
/// `mm²` is 10⁻⁶ m².
#[test]
fn prefixes_on_powered_symbols() {
    use exact_units::Fixed;
    use exact_units::prefix::{Kilo, Micro, Milli};
    use units::{Area, Density, Nit, SpecificVolume, Speed, Torque};

    assert_eq!(Fixed::<Speed, Milli, u8>::new(5).to_string(), "5 mm/s");
    assert_eq!(Fixed::<Torque, Milli, u8>::new(5).to_string(), "5 mN·m");
    assert_eq!(Fixed::<Nit, Milli, u8>::new(5).to_string(), "5 mcd/m²");
    assert_eq!(Fixed::<Area, Milli, u8>::new(5).to_string(), "5 m(m²)");
    assert_eq!(Fixed::<Area, Kilo, u8>::new(5).to_string(), "5 k(m²)");
    assert_eq!(Fixed::<Area, Micro, u8>::new(5).to_string(), "5 mm²");
    assert_eq!(
        Fixed::<SpecificVolume, Micro, u8>::new(5).to_string(),
        "5 cm³/kg"
    );
    assert_eq!(
        Fixed::<SpecificVolume, Kilo, u8>::new(5).to_string(),
        "5 k(m³/kg)"
    );
    assert_eq!(Fixed::<Density, Milli, u8>::new(5).to_string(), "5 g/m³");
}

/// A unit is who declares it (UNIT-7): this test crate's `Rpm` carries the test crate's name, and another crate's
/// `Rpm` with the very same line is another unit, which prints the same.
#[test]
fn identity_is_crate_and_name() {
    use exact_units::{MarkerId, UnitDef, UnitExpr};
    exact_units::unit! {
        /// Revolutions per minute.
        pub struct Rpm = "rpm", [rad 1, s -1], Exact(1 / 30, pi 1);
    }
    let ours = <Rpm as Unit>::EXPR.def().unwrap();
    assert_eq!(
        ours.id,
        MarkerId {
            crate_name: env!("CARGO_CRATE_NAME"),
            name: "Rpm"
        }
    );
    assert_eq!(ours.id.to_string(), "units::Rpm");
    let theirs = UnitDef {
        id: MarkerId {
            crate_name: "my_api",
            name: "Rpm",
        },
        ..*ours
    };
    let theirs: &'static UnitDef<'static> = Box::leak(Box::new(theirs));
    let theirs = UnitExpr::Named(theirs);
    assert_ne!(theirs, *<Rpm as Unit>::EXPR);
    assert_eq!(theirs.to_string(), <Rpm as Unit>::EXPR.to_string());
    assert_eq!(theirs.magnitude(), <Rpm as Unit>::EXPR.magnitude());
    assert_eq!(
        <units::Volt as Unit>::EXPR.def().unwrap().id.to_string(),
        "exact_units::Volt"
    );
    assert_eq!(units::by_id(ours.id), None);
    assert_eq!(
        units::by_id(<units::Volt as Unit>::EXPR.def().unwrap().id),
        Some(<units::Volt as Unit>::EXPR)
    );
}

/// A marker is the same unit wherever it moves in its crate, so this crate has one marker per name: `by_name` and
/// `by_id` find each one.
#[test]
fn one_marker_per_name() {
    use exact_units::UnitExpr;
    let all = units::ALL.iter();
    #[cfg(feature = "customary")]
    let all = all.chain(units::CUSTOMARY);
    let mut names = std::collections::BTreeSet::new();
    for e in all {
        let UnitExpr::Named(def) = e else {
            panic!("{e:?} in the catalogue")
        };
        assert_eq!(def.id.crate_name, "exact_units");
        assert!(names.insert(def.id.name), "{} twice", def.id.name);
        assert_eq!(units::by_id(def.id), Some(*e));
    }
}

/// A dose rate is a kind, as its dose is: Sv/h converts neither to Gy/s nor to a plain Sv/s, and Gy/s not to Sv/h.
#[cfg(feature = "radiation")]
#[test]
fn dose_rates_are_kinds() {
    use exact_units::{QuantityExpr, quantities};
    use units::{Second, SievertPerHour};

    assert_eq!(
        <SievertPerHour as Unit>::QUANTITY.const_converts(<units::GrayPerSecond as Unit>::QUANTITY),
        Some(false)
    );
    assert_eq!(
        <units::GrayPerSecond as Unit>::QUANTITY.const_converts(<SievertPerHour as Unit>::QUANTITY),
        Some(false)
    );
    assert_eq!(
        <SievertPerHour as Unit>::QUANTITY
            .const_converts(<Per<units::Sievert, Second> as Unit>::QUANTITY),
        Some(false)
    );
    assert_eq!(
        <SievertPerHour as Unit>::QUANTITY,
        QuantityExpr::of::<quantities::DoseEquivalentRate>()
    );
    assert_eq!(
        <units::GrayPerSecond as Unit>::QUANTITY,
        QuantityExpr::of::<quantities::AbsorbedDoseRate>()
    );
}

/// The nuclear group (UNIT-14): dimensions, quantities and the exact conversions each named unit was built for.
#[cfg(feature = "nuclear")]
#[test]
fn nuclear_units() {
    use exact_units::{Fixed, QuantityExpr, prefix::One, quantities};
    use units::{
        Barn, Becquerel, CoulombPerKilogram, Curie, Dalton, Gram, Gray, GregorianYear, JulianYear,
        Rad, Rem, Roentgen, Second, Sievert, TropicalYearNubase2020,
    };

    // the dalton has no quantity line, so it shares a gram's own: the dimension matches with no step, but a
    // plain `convert` to Gram still doesn't compile (the scale keeps the symbol m_u; `convert_with` and a named
    // set give a value)
    assert_eq!(<Dalton as Unit>::DIM, <Gram as Unit>::DIM);
    assert_eq!(<Dalton as Unit>::QUANTITY, <Gram as Unit>::QUANTITY);

    // the barn is an area, 10⁻²⁸ m², the dimension's own quantity, like `units::Area`
    assert_eq!(<Barn as Unit>::DIM, <units::Area as Unit>::DIM);
    assert_eq!(<Barn as Unit>::QUANTITY, <units::Area as Unit>::QUANTITY);
    assert_eq!(
        <Barn as Unit>::EXPR.magnitude(),
        Some(exact_units::Magnitude::pow10(-28))
    );

    // the curie is an activity, exactly 3.7e10 Bq
    assert_eq!(
        <Curie as Unit>::QUANTITY,
        QuantityExpr::of::<quantities::Activity>()
    );
    assert_eq!(
        Fixed::<Curie, One, u64>::new(1).convert::<Becquerel, One, u64>(),
        Some(Fixed::new(37_000_000_000))
    );

    // the rad is an absorbed dose, 0.01 Gy; its symbol is "rd", not "rad" (the radian's)
    assert_eq!(
        <Rad as Unit>::QUANTITY,
        QuantityExpr::of::<quantities::AbsorbedDose>()
    );
    assert_eq!(
        Fixed::<Gray, One, u32>::new(1).convert::<Rad, One, u32>(),
        Some(Fixed::new(100))
    );

    // the rem is a dose equivalent, 0.01 Sv, the bare sievert's own quantity
    assert_eq!(
        <Rem as Unit>::QUANTITY,
        QuantityExpr::of::<quantities::DoseEquivalent>()
    );
    assert_eq!(<Rem as Unit>::QUANTITY, <Sievert as Unit>::QUANTITY);
    assert_eq!(
        Fixed::<Sievert, One, u32>::new(1).convert::<Rem, One, u32>(),
        Some(Fixed::new(100))
    );

    // the röntgen is an exposure, 2.58e-4 C/kg exactly, the unit marker CoulombPerKilogram's quantity
    assert_eq!(
        <Roentgen as Unit>::QUANTITY,
        QuantityExpr::of::<quantities::Exposure>()
    );
    assert_eq!(
        <CoulombPerKilogram as Unit>::QUANTITY,
        QuantityExpr::of::<quantities::Exposure>()
    );
    assert_eq!(<Roentgen as Unit>::DIM, <CoulombPerKilogram as Unit>::DIM);

    // three years, never a bare one (rule 5): distinct symbols, distinct exact seconds
    assert_eq!(<JulianYear as Unit>::EXPR.factor(), 31_557_600.0);
    assert_eq!(<GregorianYear as Unit>::EXPR.factor(), 31_556_952.0);
    assert_eq!(
        <TropicalYearNubase2020 as Unit>::EXPR.magnitude(),
        Some(exact_units::Magnitude::ratio(3_155_692_608, 100))
    );
    assert_eq!(
        Fixed::<JulianYear, One, u32>::new(1).convert::<Second, One, u32>(),
        Some(Fixed::new(31_557_600))
    );
}

/// bit/s and B/s are one dimension, exact to each other, and neither is a baud or a hertz.
#[test]
fn data_rates() {
    use exact_units::Fixed;
    use exact_units::prefix::{Kibi, Kilo, One};
    use units::{BitPerSecond, BytePerSecond};

    let bits = <BitPerSecond as Unit>::DIM;
    assert!(bits.same(<BytePerSecond as Unit>::DIM));
    assert!(!bits.same(<units::Baud as Unit>::DIM));
    assert!(!bits.same(<units::Hertz as Unit>::DIM));
    let card = Fixed::<BytePerSecond, Kibi, u32>::new(3);
    assert_eq!(card.to_string(), "3 KiB/s");
    let link: Fixed<BitPerSecond, One, u32> = card.convert().expect("3 KiB/s is 24576 bit/s");
    assert_eq!(link.get(), 24_576);
    assert_eq!(
        Fixed::<BitPerSecond, Kilo, u32>::new(100).to_string(),
        "100 kbit/s"
    );
}

/// Standard gravity (UNIT-20) is an acceleration of exactly 9.80665 m/s²: one quantity with m/s², exact both ways,
/// written "g_n" with no prefix, and never read from the gram's "g".
#[test]
fn standard_gravity() {
    use exact_units::prefix::{Centi, Deci, Micro, One};
    use exact_units::{Exact, Fixed, Magnitude, PrefixPolicy, Registry, UnitExpr};
    use units::{Acceleration, Gram, StandardGravity};

    assert_eq!(<StandardGravity as Unit>::DIM, <Acceleration as Unit>::DIM);
    assert_eq!(
        <StandardGravity as Unit>::QUANTITY,
        <Acceleration as Unit>::QUANTITY
    );
    assert_eq!(
        <StandardGravity as Unit>::EXPR.magnitude(),
        Some(Magnitude::ratio(980_665, 100_000))
    );

    // 1 g_n is 9 806 650 µm/s², and back; 0.5 g_n is 4.903325 m/s²
    assert_eq!(
        Fixed::<StandardGravity, One, u32>::new(1).convert::<Acceleration, Micro, u32>(),
        Some(Fixed::new(9_806_650))
    );
    assert_eq!(
        Fixed::<Acceleration, Micro, u32>::new(29_419_950).convert::<StandardGravity, One, u8>(),
        Some(Fixed::new(3))
    );
    let lateral = Fixed::<StandardGravity, Deci, i32>::new(-5);
    let si: Fixed<Acceleration, Micro, i32> = lateral.convert().expect("0.5 g_n is whole in µm/s²");
    assert_eq!(si.get(), -4_903_325);
    assert_eq!(si.convert::<StandardGravity, Deci, i32>(), Some(lateral));
    // 9.81 m/s² is no whole number of 0.1 g_n: refused, never rounded to 1 g_n
    assert_eq!(
        Fixed::<Acceleration, Centi, u16>::new(981).convert::<StandardGravity, Deci, u16>(),
        None
    );

    assert_eq!(
        Fixed::<StandardGravity, One, u8>::new(2).to_string(),
        "2 g_n"
    );
    // a prefix it doesn't take is never written: the value is in g_n itself
    assert_eq!(lateral.to_string(), "-0.5 g_n");
    assert_eq!(format!("{lateral:?}"), "StandardGravity(-0.5 g_n i32)");
    let Some(UnitExpr::Named(def)) = units::by_name("StandardGravity") else {
        panic!("StandardGravity is no named unit")
    };
    assert!(units::ALL.contains(&&UnitExpr::Named(def)));
    assert_eq!(def.names.symbol, "g_n");
    assert_eq!(def.names.ucum, Some("[g]"));
    assert_eq!(def.names.prefixes, PrefixPolicy::None);

    let tables = [units::ALL];
    let r = Registry::new(&tables);
    assert_eq!(
        r.parse::<StandardGravity>("3 g_n").ok(),
        Some(Exact::int(3))
    );
    assert_eq!(
        r.parse::<StandardGravity>("2 standard gravities").ok(),
        Some(Exact::int(2))
    );
    assert!(r.parse::<StandardGravity>("1 g").is_err());
    assert!(r.parse::<StandardGravity>("1 mg_n").is_err());
    // str::parse, serde's reader, takes the same prefixes: none on g_n or min
    let err = "-5 dg_n".parse::<Exact<StandardGravity>>().unwrap_err();
    assert_eq!(err.to_string(), "not in g_n (it takes no prefix)");
    assert!("5 mmin".parse::<Exact<units::Minute>>().is_err());
    assert_eq!(
        "0.005 min".parse::<Exact<units::Minute>>().ok(),
        Some(Exact::new(1, 200))
    );
    assert_eq!("2 kg".parse::<Exact<Gram>>().ok(), Some(Exact::int(2000)));
    assert_eq!(r.parse::<Gram>("1 g").ok(), Some(Exact::int(1)));
    // q!'s table reads it too
    #[cfg(feature = "q")]
    assert_eq!(
        exact_units::exact!(0.5 g_n),
        Exact::<StandardGravity>::new(1, 2)
    );
}

/// Every counted marker is a base of its own: no two of them are one dimension, none is a number, and each prints its
/// own symbol.
#[test]
fn counted_markers_are_distinct() {
    use exact_units::Fixed;
    use exact_units::prefix::One;

    macro_rules! dims {
        ($($m:ident: $symbol:literal),* $(,)?) => {{
            $(assert_eq!(Fixed::<units::$m, One, u8>::new(3).to_string(), concat!("3 ", $symbol));)*
            [$(<units::$m as Unit>::DIM),*]
        }};
    }
    let all = dims!(
        Item: "item", Sample: "sample", Frame: "frame", Packet: "packet", Line: "line", Row: "row",
        Record: "record", Entry: "entry", Cycle: "cycle", Block: "block", Sector: "sector", Chunk: "chunk",
        Char: "char", Code: "code", Event: "event", Pulse: "pulse", Tick: "tick", Channel: "channel", Pin: "pin",
        Step: "step", Segment: "segment", Session: "session", Boot: "boot", Operation: "op", Argument: "arg",
        Filter: "filter", Fifo: "fifo", Buffer: "buffer", TimeQuantum: "tq", Scan: "scan", Month: "month",
        Interface: "interface", Retry: "retry", Request: "request",
    );
    for (i, a) in all.iter().enumerate() {
        assert!(!a.is_one());
        for b in all.iter().skip(i + 1) {
            assert!(!a.same(*b), "{a} and {b}");
        }
    }
}

/// A prefix on a unit with a power binds to its first factor and takes the power (UNIT-22): `Exact`'s `{}` picks the
/// one that puts the leading digit from 1 to 999, centi on a power of the metre only where none by thousands does,
/// none on a first factor that takes none; every text reads back through `str::parse` and the `Registry`.
#[cfg(all(
    feature = "mechanical",
    feature = "time",
    feature = "electrical",
    feature = "angle"
))]
#[test]
fn a_prefix_on_a_power_takes_the_power() {
    use exact_units::units::{
        Area, Meter, MomentOfInertia, Newton, Second, StandardGravity, Times, Torque, Volt, Volume,
        VolumetricFlow,
    };
    use exact_units::{Exact, Registry};

    fn check<U: Unit>(n: i128, d: u128, want: &str) {
        let x = Exact::<U>::new(n, d);
        let text = x.to_string();
        assert_eq!(text, want, "{x:?}");
        assert_eq!(text.parse::<Exact<U>>(), Ok(x), "{text} by str::parse");
        let tables = [units::ALL];
        assert_eq!(
            Registry::new(&tables).parse::<U>(&text),
            Ok(x),
            "{text} by the Registry"
        );
    }
    check::<Volume>(613, 10_000_000, "61.3 cm³");
    check::<Area>(7401, 10_000_000, "740.1 mm²");
    check::<Area>(-7401, 10_000_000, "-740.1 mm²");
    check::<Volume>(-613, 10_000_000, "-61.3 cm³");
    check::<Area>(0, 1, "0 m²");
    // centi where no prefix by thousands puts the digit from 1 to 999, the fraction on a tie
    check::<Area>(25, 10_000, "25 cm²");
    check::<Area>(1, 2, "0.5 m²");
    check::<Area>(3_200_000, 1, "3.2 km²");
    check::<Volume>(5, 1000, "5000 cm³");
    check::<Volume>(42, 10_000_000_000, "4.2 mm³");
    // compounds: the prefix on the first factor
    check::<VolumetricFlow>(613, 10_000_000, "61.3 cm³/s");
    check::<units::KinematicViscosity>(3, 1_000_000, "3 mm²/s");
    check::<Torque>(125, 10_000, "12.5 mN·m");
    check::<Times<Newton, Meter>>(125, 10_000, "12.5 mN·m");
    check::<units::Acceleration>(125, 10_000, "12.5 mm/s²");
    check::<units::Wavenumber>(2000, 1, "2 mm⁻¹");
    check::<Times<Volt, Volt>>(4, 10_000, "400 µV·V");
    // a first factor that takes no prefix gets none
    check::<MomentOfInertia>(125, 10_000, "0.0125 kg·m²");
    check::<StandardGravity>(125, 10_000, "0.0125 g_n");
    check::<units::Minute>(125, 10_000, "0.0125 min");
    check::<Per<units::Degree, Second>>(125, 10_000, "0.0125 °/s");
    // a value in litres is in the litre's prefixes
    check::<units::Litre>(613, 10_000, "61.3 mL");
}

/// Text in litres still reads on the two volume markers, and a prefix on a product in parentheses on any (UNIT-22).
#[cfg(all(feature = "mechanical", feature = "electrical"))]
#[test]
fn older_spellings_read() {
    use exact_units::Exact;
    use exact_units::units::{Ampere, Times, Volt, Volume};

    let ml: Exact<Volume> = "61.3 mL".parse().expect("litres read on a volume");
    assert_eq!(ml, Exact::new(613, 10_000_000));
    let va: Exact<Times<Volt, Ampere>> = "825 µ(V·A)".parse().expect("the old spelling reads");
    assert_eq!(va, Exact::new(825, 1_000_000));
}

mod moved {
    //! Lines with `#[moved_from(..)]` (UNIT-23), as an API marks a marker another crate declared before: the
    //! attribute is for WireWeaver's walker, every macro drops it and keeps the line's other attributes.

    exact_units::unit! {
        @table pub static UNITS;
        /// A line of text, declared in `cs_trace_api` before.
        #[moved_from(cs_trace_api::units::Line)]
        pub struct Line = "line", base;
        #[cfg(any())]
        #[moved_from(old::Gone)]
        pub struct Gone = "gone", base;
        /// Pages: renamed from `Sheet`, a chain of two earlier names.
        #[moved_from(old_api::Sheet)]
        #[moved_from(older_api::units::Leaf)]
        #[derive(PartialOrd, Ord)]
        pub struct Page = "page", base;
    }

    exact_units::scale! {
        /// A step of 70/1000.
        #[moved_from(old_api::Lsb70)]
        pub struct Step70 = "", Exact(70 / 1000);
    }

    exact_units::quantity! {
        @table pub static QUANTITIES;
        /// Lines of text, a kind of its own.
        #[moved_from(old_api::TextLines)]
        pub struct TextLines = kind [];
    }

    exact_units::origin! {
        /// The board's zero, 25 °C.
        #[moved_from(old_api::BoardZero)]
        pub struct BoardZero { above: exact_units::origins::Celsius, offset: exact_units::Offset::int(25) }
    }

    #[test]
    fn moved_from_is_dropped() {
        use exact_units::{FixedScale, Origin, QuantitySpec, Unit};

        assert_eq!(<Line as Unit>::EXPR.def().unwrap().id.name, "Line");
        assert_eq!(
            UNITS.len(),
            2,
            "the line under cfg(any()) is left out of the table"
        );
        assert_eq!(
            Page.cmp(&Page),
            core::cmp::Ordering::Equal,
            "the other attributes stay"
        );
        assert_eq!(Step70::NAME, "Step70");
        assert_eq!(QUANTITIES.len(), 1);
        assert_eq!(TextLines::DEF.id.name, "TextLines");
        assert_eq!(BoardZero::NAME, "BoardZero");
    }
}
