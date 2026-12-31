//! Unit markers: zero-size types that name a unit in a type (`Fixed<units::Volt, Milli, u16>`), never sent themselves.
//! `ww_si` has an alias of the run-time quantity of each under the same name (`ww_si::Volt`).
//!
//! Compound units outside the list are [Per] and [Times] of markers: `Fixed<Per<Torque, AngularVelocity>, One, f32>` is
//! in N·m/(rad/s). [by_name] and [ALL] give the [UnitExpr] of every named marker of this crate, for dynamic clients
//! that see a unit only by its name in introspection data.
//!
//! The markers are declared with [unit!](crate::unit), one line each with its symbol, dimension and scale: the
//! compiler gets their [Unit] impls from it, and the snapshot of this crate (WireWeaver's walker reads the same
//! lines) their docs and definitions, so clients know them without a table (INT-13).

use crate::Dim;
use crate::MAX_UNIT_DEPTH;
#[cfg(feature = "shrink_wrap")]
use crate::SIExpr;
use crate::unit::{Unit, UnitDef, UnitExpr, UnitTable};
use crate::{QuantityExpr, QuantitySpec};
use core::marker::PhantomData;
#[cfg(feature = "shrink_wrap")]
use shrink_wrap::RefBox;

#[cfg(feature = "customary")]
mod customary;
#[cfg(feature = "customary")]
pub use customary::*;

crate::unit! {
    @table
    /// Every named unit of this crate that is enabled, in the order of the docs.
    pub static ALL;

    // Time

    /// Time in seconds, s.
    ///
    /// As a device timestamp it is the device's time since its clock started, see `ww_si::Second`.
    #[cfg(feature = "time")]
    pub struct Second = "s" (long "second", ucum "s"), [s 1];

    /// Time in minutes, min (60 [Second]), a unit accepted for use with the SI (SI Brochure table 8).
    #[cfg(feature = "time")]
    pub struct Minute = "min" (long "minute", ucum "min"), [s 1], Exact(60 / 1);

    /// Time in hours, h (3600 [Second]), a unit accepted for use with the SI (SI Brochure table 8).
    #[cfg(feature = "time")]
    pub struct Hour = "h" (long "hour", ucum "h"), [s 1], Exact(3600 / 1);

    /// Time in days, d (86400 [Second]), a unit accepted for use with the SI (SI Brochure table 8): always 86400 s,
    /// also across a leap second, so a UTC calendar day with one is 1 d + 1 s.
    #[cfg(feature = "time")]
    pub struct Day = "d" (long "day", ucum "d"), [s 1], Exact(86400 / 1);

    /// Time in weeks, wk (7 [Day], 604800 [Second]): a retention or a report period. Not in the SI Brochure and without
    /// a standard symbol: `wk` is the common one.
    #[cfg(feature = "time")]
    pub struct Week = "wk" (long "week", ucum "wk"), [s 1], Exact(604800 / 1);

    /// Frequency in hertz, Hz (s⁻¹), a [Frequency](crate::quantities::Frequency): not an activity in [Becquerel].
    #[cfg(feature = "time")]
    pub struct Hertz = "Hz" (long "hertz" plural "hertz", ucum "Hz"), [s -1] quantity crate::quantities::Frequency;

    /// Frequency drift in hertz per second, Hz/s (s⁻²).
    #[cfg(feature = "time")]
    pub struct HertzPerSecond = "Hz/s" (long "hertz per second" plural "hertz per second", ucum "Hz/s"), [s -2];

    /// Symbol rate in baud, Bd (s⁻¹): one symbol per second, for a UART one bit per second on the line. A
    /// [SymbolRate](crate::quantities::SymbolRate), so it is not mixed up with a clock in [Hertz].
    #[cfg(feature = "time")]
    pub struct Baud = "Bd" (long "baud" plural "baud", ucum "Bd"), [s -1] quantity crate::quantities::SymbolRate;

    // Electrical

    /// Electric current in amperes, A.
    #[cfg(feature = "electrical")]
    pub struct Ampere = "A" (long "ampere", ucum "A"), [a 1];

    /// Voltage, electric potential or electromotive force in volts, V (kg·m²·s⁻³·A⁻¹, W/A).
    #[cfg(feature = "electrical")]
    pub struct Volt = "V" (long "volt", ucum "V"), [kg 1, m 2, s -3, a -1];

    /// Resistance, reactance or impedance in ohms, Ω (kg·m²·s⁻³·A⁻², V/A). A
    /// [Resistance](crate::quantities::Resistance): a transimpedance `Per<Volt, Ampere>` becomes one only by
    /// `as_resistance`.
    #[cfg(feature = "electrical")]
    pub struct Ohm = "Ω" (long "ohm", ucum "Ohm"), [kg 1, m 2, s -3, a -2] quantity crate::quantities::Resistance;

    /// Capacitance in farads, F (kg⁻¹·m⁻²·s⁴·A², C/V).
    #[cfg(feature = "electrical")]
    pub struct Farad = "F" (long "farad", ucum "F"), [kg -1, m -2, s 4, a 2];

    /// Admittance, conductance or susceptance in siemens, S (kg⁻¹·m⁻²·s³·A², A/V). A
    /// [Conductance](crate::quantities::Conductance): a transconductance `Per<Ampere, Volt>` becomes one only by
    /// `as_conductance`.
    #[cfg(feature = "electrical")]
    pub struct Siemens = "S" (long "siemens" plural "siemens", ucum "S"), [kg -1, m -2, s 3, a 2] quantity crate::quantities::Conductance;

    /// Inductance in henries, H (kg·m²·s⁻²·A⁻², Wb/A).
    #[cfg(feature = "electrical")]
    pub struct Henry = "H" (long "henry" plural "henries", ucum "H"), [kg 1, m 2, s -2, a -2];

    /// Electric charge in coulombs, C (s·A).
    #[cfg(feature = "electrical")]
    pub struct Coulomb = "C" (long "coulomb", ucum "C"), [s 1, a 1];

    /// Electric charge in ampere-hours, Ah (3600 [Coulomb] exactly): a battery's capacity, 3000 mAh is
    /// `Fixed<AmpereHour, Milli, u16>`.
    #[cfg(feature = "electrical")]
    pub struct AmpereHour = "Ah" (long "ampere-hour", ucum "A.h", prefixes decimal), [s 1, a 1], Exact(3600 / 1);

    /// Power in watts, W (kg·m²·s⁻³, J/s, V·A): active power, P, of ISO 80000-6 ([Power](crate::quantities::Power),
    /// next to the two below).
    #[cfg(feature = "electrical")]
    pub struct Watt = "W" (long "watt", ucum "W"), [kg 1, m 2, s -3];

    /// Energy in watt-hours, Wh (3600 J exactly): an energy meter's kWh is `Fixed<WattHour, Kilo, T>`.
    #[cfg(feature = "electrical")]
    pub struct WattHour = "Wh" (long "watt-hour", ucum "W.h", prefixes decimal), [kg 1, m 2, s -2], Exact(3600 / 1);

    /// Apparent power in volt-amperes, VA (kg·m²·s⁻³, like [Watt]): |S|, ISO 80000-6's S, of the complex power S =
    /// V·I*. An [ApparentPower](crate::quantities::ApparentPower): a product `Times<Volt, Ampere>` becomes one only
    /// through [Complex::apparent_power](crate::Complex::apparent_power), never a plain `convert`.
    #[cfg(feature = "electrical")]
    pub struct VoltAmpere = "VA" (long "volt-ampere", ucum "V.A"), [kg 1, m 2, s -3] quantity crate::quantities::ApparentPower;

    /// Reactive power in volt-amperes reactive, var (kg·m²·s⁻³, like [Watt]): Im(S), ISO 80000-6's Q, of the
    /// complex power S = V·I*. A [ReactivePower](crate::quantities::ReactivePower): never a plain [Watt] by `convert`.
    #[cfg(feature = "electrical")]
    pub struct Var = "var" (long "var"), [kg 1, m 2, s -3] quantity crate::quantities::ReactivePower;

    /// Magnetic flux in webers, Wb (kg·m²·s⁻²·A⁻¹, V·s).
    #[cfg(feature = "electrical")]
    pub struct Weber = "Wb" (long "weber", ucum "Wb"), [kg 1, m 2, s -2, a -1];

    /// Magnetic flux density in teslas, T (kg·s⁻²·A⁻¹, Wb/m²).
    #[cfg(feature = "electrical")]
    pub struct Tesla = "T" (long "tesla", ucum "T"), [kg 1, s -2, a -1];

    // Fields: electric and magnetic fields and the material constants between them

    /// Electric field strength in volts per meter, V/m (kg·m·s⁻³·A⁻¹, SI Brochure, 9th ed., table 6).
    #[cfg(feature = "fields")]
    pub struct ElectricFieldStrength = "V/m" (long "volt per metre" plural "volts per metre", ucum "V/m"), [kg 1, m 1, s -3, a -1];

    /// Magnetic field strength in amperes per meter, A/m (SI Brochure, 9th ed., table 5).
    #[cfg(feature = "fields")]
    pub struct MagneticFieldStrength = "A/m" (long "ampere per metre" plural "amperes per metre", ucum "A/m"), [m -1, a 1] quantity crate::quantities::MagnetizingField;

    /// Current density in amperes per square meter, A/m² (SI Brochure, 9th ed., table 5): a trace's or a wire's A/mm²
    /// is `Fixed<CurrentDensity, Mega, T>`.
    #[cfg(feature = "fields")]
    pub struct CurrentDensity = "A/m²" (long "ampere per square metre" plural "amperes per square metre", ucum "A/m2"), [m -2, a 1];

    /// Electric charge density in coulombs per cubic meter, C/m³ (m⁻³·s·A, SI Brochure, 9th ed., table 6).
    #[cfg(feature = "fields")]
    pub struct ChargeDensity = "C/m³" (long "coulomb per cubic metre" plural "coulombs per cubic metre", ucum "C/m3"), [m -3, s 1, a 1];

    /// Electric displacement (electric flux density) or surface charge density in coulombs per square meter, C/m²
    /// (m⁻²·s·A, SI Brochure, 9th ed., table 6).
    #[cfg(feature = "fields")]
    pub struct ElectricDisplacement = "C/m²" (long "coulomb per square metre" plural "coulombs per square metre", ucum "C/m2"), [m -2, s 1, a 1] quantity crate::quantities::ElectricFluxDensity;

    /// Permittivity in farads per meter, F/m (kg⁻¹·m⁻³·s⁴·A², SI Brochure, 9th ed., table 6); also a cable's
    /// capacitance per length.
    #[cfg(feature = "fields")]
    pub struct Permittivity = "F/m" (long "farad per metre" plural "farads per metre", ucum "F/m"), [kg -1, m -3, s 4, a 2];

    /// Permeability in henries per meter, H/m (kg·m·s⁻²·A⁻², SI Brochure, 9th ed., table 6); also a cable's
    /// inductance per length.
    #[cfg(feature = "fields")]
    pub struct Permeability = "H/m" (long "henry per metre" plural "henries per metre", ucum "H/m"), [kg 1, m 1, s -2, a -2];

    /// Electrical resistivity in ohm meters, Ω·m (kg·m³·s⁻³·A⁻²): copper is about 17 nΩ·m.
    #[cfg(feature = "fields")]
    pub struct Resistivity = "Ω·m" (long "ohm metre", ucum "Ohm.m"), [kg 1, m 3, s -3, a -2];

    /// Electrical conductivity in siemens per meter, S/m (kg⁻¹·m⁻³·s³·A²): seawater is about 5 S/m.
    #[cfg(feature = "fields")]
    pub struct Conductivity = "S/m" (long "siemens per metre" plural "siemens per metre", ucum "S/m"), [kg -1, m -3, s 3, a 2];

    // Mechanical

    /// Length in meters, m.
    #[cfg(feature = "mechanical")]
    pub struct Meter = "m" (long "metre", ucum "m"), [m 1];

    /// Length in kilometers, km: a fibre's own unit, so `Per<Loss<Decibel>, Kilometre>` reads as it prints,
    /// "dB/km" (0.2 dB/km at 1550 nm is typical). A unit of its own, not `Meter` in a prefixed scale: `{}` of a
    /// `Per<Loss<Decibel>, Meter>` in `Milli` writes `dB/km` too, but `{:#}` and the `with_unit` text write a value in
    /// a unit's bare symbol ([write_unit](crate::tree::write_unit) with [Prefix::Unit](crate::Prefix::Unit)), so
    /// "dB/km" there needs its own marker, as [Litre] already does for volume.
    #[cfg(feature = "mechanical")]
    pub struct Kilometre = "km" (long "kilometre", ucum "km"), [m 1], Exact(1000 / 1);

    /// Length in hundreds of meters, 100 m: a cable datasheet's own unit, so `Per<Loss<Decibel>, Metres100>` reads
    /// as it prints, "dB/100 m".
    #[cfg(feature = "mechanical")]
    pub struct Metres100 = "100 m" (ucum "hm"), [m 1], Exact(100 / 1);

    /// Length in hundreds of feet (international foot), 100 ft = 30.48 m: a cable datasheet's own unit, so
    /// `Per<Loss<Decibel>, Feet100>` reads as it prints, "dB/100 ft". A crate convenience scaled on
    /// [FootInternational], not a unit of its own in NIST SP 811, so it stays out of the sourced customary
    /// catalogue (`customary::sourced`).
    #[cfg(all(feature = "mechanical", feature = "customary"))]
    pub struct Feet100 = "100 ft", [m 1], Exact(381 / 1, pow10 -2, pow2 3);

    /// Length times frequency in centimetre-megahertz, cm·MHz (10⁴ m·Hz, the dimension of a speed): medical
    /// ultrasound's own unit for frequency-scaled attenuation, α(f) = α₀·f, so `Per<Loss<Decibel>,
    /// CentimetreMegahertz>` prints as a datasheet writes it, "dB/(cm·MHz)" (soft tissue ≈ 0.5), the middle dot
    /// parenthesizing the denominator as a `rad/s` one already does. A marker of its own, not `Times<Meter, Hertz>`
    /// in a prefixed scale, for the same reason as [Metres100] and [Kilometre].
    #[cfg(feature = "mechanical")]
    pub struct CentimetreMegahertz = "cm·MHz" (ucum "cm.MHz"), [m 1, s -1], Exact(10000 / 1);

    /// Mass in grams, g (10⁻³ kg): 5 kg is `Gram::kilo(5u8)`.
    #[cfg(feature = "mechanical")]
    pub struct Gram = "g" (long "gram", ucum "g", prefixes decimal), [kg 1], Pow10(-3);

    /// Force or weight in newtons, N (kg·m·s⁻²).
    #[cfg(feature = "mechanical")]
    pub struct Newton = "N" (long "newton", ucum "N"), [kg 1, m 1, s -2];

    /// Pressure or stress in pascals, Pa (kg·m⁻¹·s⁻², N/m²).
    #[cfg(feature = "mechanical")]
    pub struct Pascal = "Pa" (long "pascal", ucum "Pa"), [kg 1, m -1, s -2];

    /// Energy, work or heat in joules, J (kg·m²·s⁻², N·m, W·s).
    #[cfg(feature = "mechanical")]
    pub struct Joule = "J" (long "joule", ucum "J"), [kg 1, m 2, s -2];

    /// Torque or moment of force in newton-meters, N·m, counted as joules per radian (kg·m²·s⁻²·rad⁻¹): not the
    /// dimension of a [Joule], and a torque times an [AngularVelocity] is a [Watt].
    #[cfg(feature = "mechanical")]
    pub struct Torque = "N·m" (long "newton metre", ucum "N.m"), [kg 1, m 2, s -2, rad -1];

    /// Volume in litres, L (10⁻³ m³).
    #[cfg(feature = "mechanical")]
    pub struct Litre = "L" (long "litre", aliases ["l"], ucum "L", prefixes decimal), [m 3], Pow10(-3);

    /// Volumetric flow in cubic meters per second, m³/s. A prefix binds to the metre, like a [Volume]'s: `5 cm³/s` for
    /// `Micro`; `5 mL/s` reads too.
    #[cfg(feature = "mechanical")]
    pub struct VolumetricFlow = "m³/s" (long "cubic metre per second" plural "cubic metres per second", ucum "m3/s"), [m 3, s -1];

    /// Speed in meters per second, m/s.
    #[cfg(feature = "mechanical")]
    pub struct Speed = "m/s" (long "metre per second" plural "metres per second", ucum "m/s"), [m 1, s -1];

    /// Acceleration in meters per second squared, m/s².
    #[cfg(feature = "mechanical")]
    pub struct Acceleration = "m/s²" (long "metre per second squared" plural "metres per second squared", ucum "m/s2"), [m 1, s -2];

    /// Acceleration in standard gravity, g_n: 9.80665 m/s² exactly, the standard acceleration of free fall the 3rd
    /// CGPM (1901) defined. A robot's 0.5 g of lateral acceleration is `Fixed<StandardGravity, Deci, T>::new(5)`,
    /// an [Acceleration] by `convert`. The symbol is the CGPM's g_n, never a bare "g", which is [Gram]'s, and it
    /// takes no prefix: "mg" is a milligram.
    #[cfg(feature = "mechanical")]
    pub struct StandardGravity = "g_n" (long "standard gravity" plural "standard gravities", ucum "[g]", prefixes none), [m 1, s -2], Exact(196133 / 1, pow10 -4, pow2 -1);

    /// Jerk in meters per second cubed, m/s³.
    #[cfg(feature = "mechanical")]
    pub struct Jerk = "m/s³" (ucum "m/s3"), [m 1, s -3];

    /// Snap or jounce in meters per second to the fourth, m/s⁴.
    #[cfg(feature = "mechanical")]
    pub struct Snap = "m/s⁴" (ucum "m/s4"), [m 1, s -4];

    /// Yank, the rate of change of force, in newtons per second, N/s (kg·m·s⁻³).
    #[cfg(feature = "mechanical")]
    pub struct Yank = "N/s" (long "newton per second" plural "newtons per second", ucum "N/s"), [kg 1, m 1, s -3];

    /// Area in square meters, m² (SI Brochure, 9th ed., table 5). A prefix binds to the metre and the power applies
    /// to both: a `Fixed<Area, Micro, T>` is written `5 mm²`, and a `Fixed<Area, Milli, T>`, which no prefix on the
    /// metre makes, `5 m(m²)`.
    #[cfg(feature = "mechanical")]
    pub struct Area = "m²" (long "square metre", ucum "m2"), [m 2];

    /// Volume in cubic meters, m³ (SI Brochure, 9th ed., table 5); a litre is [Litre], 10⁻³ m³. A prefix binds to the
    /// metre: a `Fixed<Volume, Milli, T>` is written `5 dm³`, in `Micro` `5 cm³`, in `Nano` `5 mm³`; `5 L`, `5 mL` and
    /// `5 µL` read too. A value in litres is a [Litre]: `5 mL`.
    #[cfg(feature = "mechanical")]
    pub struct Volume = "m³" (long "cubic metre", ucum "m3"), [m 3];

    /// Wavenumber in reciprocal meters, m⁻¹ (SI Brochure, 9th ed., table 5): the cm⁻¹ of spectroscopy is
    /// `Fixed<Wavenumber, Hecto, T>`, 100 m⁻¹, written `5 cm⁻¹`.
    #[cfg(feature = "mechanical")]
    pub struct Wavenumber = "m⁻¹" (long "reciprocal metre", ucum "m-1"), [m -1];

    /// Density, mass density or mass concentration in kilograms per cubic meter, kg/m³ (SI Brochure, 9th ed.,
    /// table 5); g/L is the same unit. A scale is written on the gram over the cubic metre, `5 mg/m³` for `Micro`;
    /// `5 mg/L` reads too. A value in grams per litre is a `Per<Gram, Litre>`: `5 mg/L`.
    #[cfg(feature = "mechanical")]
    pub struct Density = "kg/m³" (long "kilogram per cubic metre" plural "kilograms per cubic metre", ucum "kg/m3"), [kg 1, m -3];

    /// Density in grams per cubic centimetre, g/cm³ (10³ kg/m³, also kg/L): water is about 1 g/cm³.
    #[cfg(feature = "mechanical")]
    pub struct GramPerCubicCentimeter = "g/cm³" (long "gram per cubic centimetre" plural "grams per cubic centimetre", ucum "g/cm3"), [kg 1, m -3], Pow10(3);

    /// Surface density, mass per area, in kilograms per square meter, kg/m² (SI Brochure, 9th ed., table 5): a paper's
    /// grammage in g/m² is `Fixed<SurfaceDensity, Milli, T>`.
    #[cfg(feature = "mechanical")]
    pub struct SurfaceDensity = "kg/m²" (long "kilogram per square metre" plural "kilograms per square metre", ucum "kg/m2"), [kg 1, m -2];

    /// Specific volume in cubic meters per kilogram, m³/kg (SI Brochure, 9th ed., table 5).
    #[cfg(feature = "mechanical")]
    pub struct SpecificVolume = "m³/kg" (long "cubic metre per kilogram" plural "cubic metres per kilogram", ucum "m3/kg"), [m 3, kg -1];

    /// Mass flow rate in kilograms per second, kg/s.
    #[cfg(feature = "mechanical")]
    pub struct MassFlow = "kg/s" (long "kilogram per second" plural "kilograms per second", ucum "kg/s"), [kg 1, s -1];

    /// Momentum or impulse in kilogram meters per second, kg·m/s (N·s).
    #[cfg(feature = "mechanical")]
    pub struct Momentum = "kg·m/s" (ucum "kg.m/s"), [kg 1, m 1, s -1];

    /// Angular momentum in kilogram square meters per second, kg·m²/s, counted as joule seconds per radian
    /// (kg·m²·s⁻¹·rad⁻¹), like [Torque]: a [MomentOfInertia] times an [AngularVelocity], and a [Torque] times a
    /// [Second].
    #[cfg(feature = "mechanical")]
    pub struct AngularMomentum = "kg·m²/s" (ucum "kg.m2/s"), [kg 1, m 2, s -1, rad -1];

    /// Moment of inertia in kilogram square meters, kg·m², counted per square radian (kg·m²·rad⁻²): times an
    /// [AngularAcceleration] it is a [Torque], and ½·I·ω² is a [Joule].
    #[cfg(feature = "mechanical")]
    pub struct MomentOfInertia = "kg·m²" (ucum "kg.m2"), [kg 1, m 2, rad -2];

    /// Surface tension in newtons per meter, N/m (kg·s⁻², SI Brochure, 9th ed., table 6); also a spring's stiffness.
    #[cfg(feature = "mechanical")]
    pub struct SurfaceTension = "N/m" (long "newton per metre" plural "newtons per metre", ucum "N/m"), [kg 1, s -2];

    /// Dynamic viscosity in pascal seconds, Pa·s (kg·m⁻¹·s⁻¹, SI Brochure, 9th ed., table 6): water at 20 °C is about
    /// 1 mPa·s.
    #[cfg(feature = "mechanical")]
    pub struct DynamicViscosity = "Pa·s" (long "pascal second", ucum "Pa.s"), [kg 1, m -1, s -1];

    /// Kinematic viscosity, or a diffusivity, in square meters per second, m²/s: a dynamic viscosity over a density.
    /// The centistokes of oils is `Fixed<KinematicViscosity, Micro, T>`, 1 mm²/s.
    #[cfg(feature = "mechanical")]
    pub struct KinematicViscosity = "m²/s" (long "square metre per second" plural "square metres per second", ucum "m2/s"), [m 2, s -1];


    /// Power density, or a volumetric heat source, in watts per cubic meter, W/m³ (kg·m⁻¹·s⁻³).
    #[cfg(feature = "mechanical")]
    pub struct PowerDensity = "W/m³" (long "watt per cubic metre" plural "watts per cubic metre", ucum "W/m3"), [kg 1, m -1, s -3];

    // Angle

    /// Angle in radians, rad: a base dimension of its own here, so an angle doesn't mix with a [Ratio].
    #[cfg(feature = "angle")]
    pub struct Radian = "rad" (long "radian", ucum "rad", prefixes decimal), base;

    /// Angle in degrees of arc, ° (π/180 rad, exactly: an exact [Magnitude](crate::Magnitude)).
    #[cfg(feature = "angle")]
    pub struct Degree = "°" (long "degree", ucum "deg"), [rad 1], Exact(1 / 180, pi 1);

    /// Angle in turns (revolutions), rev (2π rad, exactly). A binary angle where 65536 is a full turn is
    /// `Fixed<Turn, Rational<1, 65536>, u16>`.
    #[cfg(feature = "angle")]
    pub struct Turn = "rev" (long "revolution"), [rad 1], Exact(2 / 1, pi 1);

    /// Solid angle in steradians, sr (rad²).
    #[cfg(feature = "angle")]
    pub struct Steradian = "sr" (long "steradian", ucum "sr"), [rad 2];

    /// Angular velocity in radians per second, rad/s (rad·s⁻¹): not a [Hertz], a turn is 2π rad.
    #[cfg(feature = "angle")]
    pub struct AngularVelocity = "rad/s" (long "radian per second" plural "radians per second", ucum "rad/s"), [rad 1, s -1];

    /// Angular acceleration in radians per second squared, rad/s² (rad·s⁻²).
    #[cfg(feature = "angle")]
    pub struct AngularAcceleration = "rad/s²" (long "radian per second squared" plural "radians per second squared", ucum "rad/s2"), [rad 1, s -2];

    // Levels: the neper is a base of its own (a distinguished base of this crate), like the radian, so a level doesn't mix
    // with a Ratio and a rate of one (Np/m, dB/s) not with a wavenumber or a hertz. A loss is a second base: a loss and
    // a gain of the same number are each other's negation, crossed by the named steps `as_loss` and `as_gain`.

    /// A level in nepers, Np: ln(F/F₀) of a root-power quantity, ½·ln(P/P₀) of a power, so a field level and its
    /// power level are the same number (ISO 80000-3, IEC 60027-3). Signed as a gain: a decay is negative. A base of
    /// its own here: [Fixed::to_level](crate::Fixed::to_level) and [to_gain](crate::Fixed::to_gain) cross from and to
    /// a gain (V/V, W/W).
    #[cfg(feature = "levels")]
    pub struct Neper = "Np" (long "neper", ucum "Np"), base;

    /// A level in decibels, dB ((ln 10)/20 [Neper], exactly): 20·lg of a root-power ratio, 10·lg of a power ratio,
    /// the same number for both. Signed as a gain.
    #[cfg(feature = "levels")]
    pub struct Decibel = "dB" (long "decibel", ucum "dB"), base(Neper), Exact(1 / 20, ln10 1);

    /// A level in bels, B ((ln 10)/2 [Neper], 10 [Decibel]), the unit the decibel is a tenth of (IEC 80000-3). Its
    /// symbol is the byte's too: text reads `5 B` as one of them only where the quantity it goes into says which.
    #[cfg(feature = "levels")]
    pub struct Bel = "B" (long "bel", ucum "B"), base(Neper), Exact(1 / 2, ln10 1);

    /// A level in stops ((ln 2)/2 [Neper], exactly): log2 of a power ratio, the factor of 2 in light of photography,
    /// 2·log2 of a root-power one. Exif's APEX values (CIPA DC-008 Annex C: Av, Tv, Bv, Sv, Ev) are levels in it. Not
    /// the octave of a frequency interval, whose ratio is of no power: a stop of a light ratio is 3.0103 [Decibel].
    #[cfg(feature = "levels")]
    pub struct Stop = "stop" (long "stop"), base(Neper), Exact(1 / 2, ln2 1);

    /// A loss in nepers, Np: a [Neper] level signed as a loss, positive for a decay, as attenuation coefficients and
    /// datasheets write it. A base of its own, so a loss doesn't convert to a gain: `as_gain` negates. Written
    /// `Loss<Neper>` ([Loss]).
    #[cfg(feature = "levels")]
    pub struct NeperLoss = "Np" (long "neper", ucum "Np"), base;

    /// A loss in decibels, dB ((ln 10)/20 [NeperLoss], exactly): a cable's 17.7 dB/100 m is
    /// `Per<Loss<Decibel>, _>` of +17.7. Written `Loss<Decibel>` ([Loss]).
    #[cfg(feature = "levels")]
    pub struct DecibelLoss = "dB" (long "decibel", ucum "dB"), base(NeperLoss), Exact(1 / 20, ln10 1);

    /// Absorbance A = −lg T of a transmitted power ratio T, AU ((ln 10)/2 [NeperLoss], exactly): the loss in bels of
    /// power, so 1 AU is 10 dB. Decadic, and positive for a decay as a [DecibelLoss] is; a lab's "OD".
    /// `Fixed<Absorbance, Milli, _>` prints in AU (`0.622 AU`), as AU takes no prefix. [to_gain](crate::Fixed::to_gain)
    /// into `Per<Watt, Watt>` is T.
    #[cfg(feature = "levels")]
    pub struct Absorbance = "AU" (long "absorbance unit"), base(NeperLoss), Exact(1 / 2, ln10 1);

    /// Optical depth τ = −ln T of a transmitted power ratio T, τ (½ [NeperLoss], exactly): power falls as e^(−τ), its
    /// field as e^(−τ/2), so 1 Np of loss is 2 of depth. τ = ln 10 · A of an [Absorbance], a conversion by name for
    /// integers.
    #[cfg(feature = "levels")]
    pub struct OpticalDepth = "τ" (ascii "tau"), base(NeperLoss), Exact(1 / 2);



    // Thermal

    /// Thermodynamic temperature in kelvins, K.
    #[cfg(feature = "thermal")]
    pub struct Kelvin = "K" (long "kelvin", ucum "K"), [k 1];

    /// Heat flux density in watts per square meter, W/m² (kg·s⁻³, SI Brochure, 9th ed., table 6): heat through a
    /// surface. The same unit as [Irradiance], and converts to it.
    #[cfg(feature = "thermal")]
    pub struct HeatFluxDensity = "W/m²" (long "watt per square metre" plural "watts per square metre", ucum "W/m2"), [kg 1, s -3];

    /// Heat capacity in joules per kelvin, J/K (kg·m²·s⁻²·K⁻¹, SI Brochure, 9th ed., table 6). `Per<Joule, Kelvin>`
    /// converts to it; an [Entropy] doesn't.
    #[cfg(feature = "thermal")]
    pub struct HeatCapacity = "J/K" (long "joule per kelvin" plural "joules per kelvin", ucum "J/K"), [kg 1, m 2, s -2, k -1];


    /// Specific heat capacity in joules per kilogram kelvin, J/(kg·K) (m²·s⁻²·K⁻¹, SI Brochure, 9th ed., table 6):
    /// water is about 4186 J/(kg·K).
    #[cfg(feature = "thermal")]
    pub struct SpecificHeatCapacity = "J/(kg·K)" (ucum "J/(kg.K)"), [m 2, s -2, k -1];

    /// Thermal conductivity in watts per meter kelvin, W/(m·K) (kg·m·s⁻³·K⁻¹, SI Brochure, 9th ed., table 6): a
    /// thermal pad's datasheet value.
    #[cfg(feature = "thermal")]
    pub struct ThermalConductivity = "W/(m·K)" (ucum "W/(m.K)"), [kg 1, m 1, s -3, k -1];

    /// Thermal conductance in watts per kelvin, W/K (kg·m²·s⁻³·K⁻¹): the inverse of a [ThermalResistance].
    #[cfg(feature = "thermal")]
    pub struct ThermalConductance = "W/K" (long "watt per kelvin" plural "watts per kelvin", ucum "W/K"), [kg 1, m 2, s -3, k -1];

    /// Thermal resistance in kelvins per watt, K/W (kg⁻¹·m⁻²·s³·K): a heatsink's, a package's θJA. Times a [Watt] it
    /// is a temperature rise in [Kelvin].
    #[cfg(feature = "thermal")]
    pub struct ThermalResistance = "K/W" (long "kelvin per watt" plural "kelvins per watt", ucum "K/W"), [kg -1, m -2, s 3, k 1];

    /// Heat transfer coefficient in watts per square meter kelvin, W/(m²·K) (kg·s⁻³·K⁻¹): convection from a surface.
    #[cfg(feature = "thermal")]
    pub struct HeatTransferCoefficient = "W/(m²·K)" (ucum "W/(m2.K)"), [kg 1, s -3, k -1];

    // Chemical

    /// Amount of substance in moles, mol.
    #[cfg(feature = "chemical")]
    pub struct Mole = "mol" (long "mole", ucum "mol"), [mol 1];

    /// Catalytic activity in katals, kat (mol·s⁻¹).
    #[cfg(feature = "chemical")]
    pub struct Katal = "kat" (long "katal", ucum "kat"), [mol 1, s -1];

    /// Amount concentration (molarity) in moles per cubic meter, mol/m³ (SI Brochure, 9th ed., table 5); a mol/L is
    /// [MolePerLitre], 10³ mol/m³.
    #[cfg(feature = "chemical")]
    pub struct MolarConcentration = "mol/m³" (long "mole per cubic metre" plural "moles per cubic metre", ucum "mol/m3"), [mol 1, m -3];

    /// Amount concentration in moles per litre, mol/L (10³ mol/m³): the chemist's molar, M.
    #[cfg(feature = "chemical")]
    pub struct MolePerLitre = "mol/L" (long "mole per litre" plural "moles per litre", ucum "mol/L"), [mol 1, m -3], Pow10(3);

    /// A concentration times a path length in molar centimeters, M·cm (10 mol/m²): what a molar absorptivity is per,
    /// `Per<Absorbance, MolarCentimeter>` printing AU/(M·cm), the L/(mol·cm) of tables.
    #[cfg(feature = "chemical")]
    pub struct MolarCentimeter = "M·cm", [mol 1, m -2], Pow10(1);

    /// Molality in moles per kilogram of solvent, mol/kg.
    #[cfg(feature = "chemical")]
    pub struct Molality = "mol/kg" (long "mole per kilogram" plural "moles per kilogram", ucum "mol/kg"), [mol 1, kg -1];

    /// Molar mass in kilograms per mole, kg/mol; the g/mol of tables is [GramPerMole].
    #[cfg(feature = "chemical")]
    pub struct MolarMass = "kg/mol" (long "kilogram per mole" plural "kilograms per mole", ucum "kg/mol"), [kg 1, mol -1];

    /// Molar mass in grams per mole, g/mol (10⁻³ kg/mol): water is about 18.015 g/mol.
    #[cfg(feature = "chemical")]
    pub struct GramPerMole = "g/mol" (long "gram per mole" plural "grams per mole", ucum "g/mol"), [kg 1, mol -1], Pow10(-3);

    /// Molar energy in joules per mole, J/mol (kg·m²·s⁻²·mol⁻¹, SI Brochure, 9th ed., table 6).
    #[cfg(feature = "chemical")]
    pub struct MolarEnergy = "J/mol" (long "joule per mole" plural "joules per mole", ucum "J/mol"), [kg 1, m 2, s -2, mol -1];

    /// Molar heat capacity in joules per mole kelvin, J/(mol·K) (SI Brochure, 9th ed., table 6): the gas constant R is
    /// 8.314.. J/(mol·K).
    #[cfg(feature = "chemical")]
    pub struct MolarHeatCapacity = "J/(mol·K)" (ucum "J/(mol.K)"), [kg 1, m 2, s -2, k -1, mol -1];

    // Photometric

    /// Luminous intensity in candelas, cd.
    #[cfg(feature = "photometric")]
    pub struct Candela = "cd" (long "candela", ucum "cd"), [cd 1];

    /// Luminous flux in lumens, lm (cd·sr, cd·rad²).
    #[cfg(feature = "photometric")]
    pub struct Lumen = "lm" (long "lumen", ucum "lm"), [cd 1, rad 2];

    /// Illuminance in lux, lx (cd·rad²·m⁻², lm/m²).
    #[cfg(feature = "photometric")]
    pub struct Lux = "lx" (long "lux" plural "lux", ucum "lx"), [cd 1, rad 2, m -2];

    /// Luminance in candelas per square meter, cd/m² (SI Brochure, 9th ed., table 5), the nit: a display's
    /// brightness. Text input also takes `nit` and `nt`.
    #[cfg(feature = "photometric")]
    pub struct Nit = "cd/m²" (long "nit", aliases ["nit", "nt"], ucum "cd/m2", prefixes decimal), [cd 1, m -2];

    /// Luminous efficacy in lumens per watt, lm/W (cd·rad²·kg⁻¹·m⁻²·s³): an LED's light per electrical watt.
    #[cfg(feature = "photometric")]
    pub struct LuminousEfficacy = "lm/W" (long "lumen per watt" plural "lumens per watt", ucum "lm/W"), [cd 1, rad 2, kg -1, m -2, s 3];

    // Radiometric

    /// Irradiance in watts per square meter, W/m² (kg·s⁻³, SI Brochure, 9th ed., table 6): sunlight on a solar panel,
    /// about 1000 W/m² at noon. The same unit as [HeatFluxDensity], and converts to it.
    #[cfg(feature = "radiometric")]
    pub struct Irradiance = "W/m²" (long "watt per square metre" plural "watts per square metre", ucum "W/m2"), [kg 1, s -3];

    /// Radiant intensity in watts per steradian, W/sr (kg·m²·s⁻³·rad⁻², SI Brochure, 9th ed., table 6): an IR LED's.
    #[cfg(feature = "radiometric")]
    pub struct RadiantIntensity = "W/sr" (long "watt per steradian" plural "watts per steradian", ucum "W/sr"), [kg 1, m 2, s -3, rad -2];

    /// Radiance in watts per square meter steradian, W/(m²·sr) (kg·s⁻³·rad⁻², SI Brochure, 9th ed., table 6).
    #[cfg(feature = "radiometric")]
    pub struct Radiance = "W/(m²·sr)" (ucum "W/(m2.sr)"), [kg 1, s -3, rad -2];

    // Radiation

    /// Radioactivity in becquerels, Bq (s⁻¹), an [Activity](crate::quantities::Activity): not a frequency in [Hertz].
    #[cfg(feature = "radiation")]
    pub struct Becquerel = "Bq" (long "becquerel", ucum "Bq"), [s -1] quantity crate::quantities::Activity;

    /// Particle fluence in particles per square meter, m⁻², a [Fluence](crate::quantities::Fluence).
    #[cfg(feature = "radiation")]
    pub struct PerSquareMeter = "m⁻²" (ascii "m^-2", long "per square metre" plural "per square metre", ucum "m-2"), [m -2] quantity crate::quantities::Fluence;

    /// Particle fluence in particles per square centimeter, cm⁻² (10⁴ m⁻²), a [Fluence](crate::quantities::Fluence).
    #[cfg(feature = "radiation")]
    pub struct PerSquareCentimeter = "cm⁻²" (ascii "cm^-2", long "per square centimetre" plural "per square centimetre", ucum "cm-2"), [m -2] quantity crate::quantities::Fluence, Pow10(4);

    /// Particle fluence rate in particles per square meter per second, m⁻²·s⁻¹, a
    /// [FluenceRate](crate::quantities::FluenceRate).
    #[cfg(feature = "radiation")]
    pub struct PerSquareMeterSecond = "m⁻²·s⁻¹" (ascii "m^-2.s^-1", long "per square metre second" plural "per square metre second", ucum "m-2.s-1"), [m -2, s -1] quantity crate::quantities::FluenceRate;

    /// Particle fluence rate in particles per square centimeter per second, cm⁻²·s⁻¹ (10⁴ m⁻²·s⁻¹), a
    /// [FluenceRate](crate::quantities::FluenceRate): a reactor's neutron flux.
    #[cfg(feature = "radiation")]
    pub struct PerSquareCentimeterSecond = "cm⁻²·s⁻¹" (ascii "cm^-2.s^-1", long "per square centimetre second" plural "per square centimetre second", ucum "cm-2.s-1"), [m -2, s -1] quantity crate::quantities::FluenceRate, Pow10(4);

    /// Absorbed dose in grays, Gy (m²·s⁻², J/kg), an [AbsorbedDose](crate::quantities::AbsorbedDose): not a dose
    /// in [Sievert], which weights it by the radiation, and not a kerma, which the SI also gives the gray
    /// ([Kerma](crate::quantities::Kerma), `Of<Kerma, Gray>`).
    #[cfg(feature = "radiation")]
    pub struct Gray = "Gy" (long "gray", ucum "Gy"), [m 2, s -2] quantity crate::quantities::AbsorbedDose;

    /// Dose equivalent in sieverts, Sv (m²·s⁻², J/kg): the SI's [DoseEquivalent](crate::quantities::DoseEquivalent),
    /// H = Q·D (CIPM 2002, Recommendation 2). ICRP's equivalent dose H_T and effective dose E share the sievert and
    /// are [EquivalentDose] and [EffectiveDose]. Not an absorbed dose in [Gray].
    #[cfg(feature = "radiation")]
    pub struct Sievert = "Sv" (long "sievert", ucum "Sv"), [m 2, s -2] quantity crate::quantities::DoseEquivalent;

    /// Energy in electron-volts, eV: 1.602176634·10⁻¹⁹ J exactly, the elementary charge times a volt (SI Brochure, 9th
    /// ed., table 8; exact since the 2019 SI fixed e).
    #[cfg(feature = "radiation")]
    pub struct ElectronVolt = "eV" (long "electronvolt", ucum "eV", prefixes decimal), [kg 1, m 2, s -2], Exact(1602176634 / 1, pow10 -28);

    /// Linear energy transfer in kiloelectronvolts per micrometre, keV/µm (1.602176634·10⁻¹⁰ J/m exactly), a
    /// [LinearEnergyTransfer](crate::quantities::LinearEnergyTransfer), not a force: the L of the quality factor
    /// Q(L) ([radiation](crate::radiation)).
    #[cfg(feature = "radiation")]
    pub struct KiloElectronVoltPerMicrometer = "keV/µm" (long "kiloelectronvolt per micrometre" plural "kiloelectronvolts per micrometre", ascii "keV/um", ucum "keV/um"), [kg 1, m 1, s -2] quantity crate::quantities::LinearEnergyTransfer, Exact(1602176634 / 1, pow10 -19);

    /// Exposure to X and γ rays in coulombs per kilogram, C/kg (kg⁻¹·s·A, SI Brochure, 9th ed., table 6), an
    /// [Exposure](crate::quantities::Exposure): not a specific charge, though both are C/kg.
    #[cfg(feature = "radiation")]
    pub struct CoulombPerKilogram = "C/kg" (long "coulomb per kilogram" plural "coulombs per kilogram", ucum "C/kg"), [kg -1, s 1, a 1] quantity crate::quantities::Exposure;

    /// Absorbed dose rate in grays per second, Gy/s (m²·s⁻³, SI Brochure, 9th ed., table 6), an
    /// [AbsorbedDoseRate](crate::quantities::AbsorbedDoseRate): not a dose equivalent rate in [SievertPerHour].
    #[cfg(feature = "radiation")]
    pub struct GrayPerSecond = "Gy/s" (long "gray per second" plural "grays per second", ucum "Gy/s"), [m 2, s -3] quantity crate::quantities::AbsorbedDoseRate;

    /// Dose equivalent rate in sieverts per hour, Sv/h (1/3600 Sv/s), a
    /// [DoseEquivalentRate](crate::quantities::DoseEquivalentRate): a dosimeter's µSv/h is
    /// `Fixed<SievertPerHour, Micro, T>`. Not an absorbed dose rate in [GrayPerSecond].
    #[cfg(feature = "radiation")]
    pub struct SievertPerHour = "Sv/h" (long "sievert per hour" plural "sieverts per hour", ucum "Sv/h"), [m 2, s -3] quantity crate::quantities::DoseEquivalentRate, Exact(1 / 3600);

    // Nuclear: outside the SI, opt-in as `customary` is, not in `quantities` or `std`.

    /// The dalton (unified atomic mass unit), Da, 1 Da = 1 u = m_u: one twelfth of a ¹²C atom's mass (SI Brochure,
    /// 9th ed., table 8, note). m_u is measured (NUM-32), so its scale keeps the symbol, and a value comes only
    /// from a named set of constants, `convert_with`. No `quantity` line, as [Gram]'s kg has none: both share
    /// their dimension's own quantity, so the dimension matches with no step, but a plain `convert` to a gram still
    /// doesn't compile, as the factor is no fraction without the set.
    #[cfg(feature = "nuclear")]
    pub struct Dalton = "Da" (long "dalton"), [kg 1], Exact(1 / 1, m_u 1);

    /// Area in barns, b (10⁻²⁸ m², SI Brochure, 9th ed., table 8): a nuclear cross section.
    #[cfg(feature = "nuclear")]
    pub struct Barn = "b" (long "barn", ucum "bn"), [m 2], Pow10(-28);

    /// Activity in curies, Ci (3.7·10¹⁰ Bq exactly; 12th CGPM, 1964, Resolution 7; SI Brochure, 9th ed., appendix 1),
    /// an [Activity](crate::quantities::Activity): not a frequency in [Hertz].
    #[cfg(feature = "nuclear")]
    pub struct Curie = "Ci" (long "curie", ucum "Ci"), [s -1] quantity crate::quantities::Activity, Exact(37 / 1, pow10 9);

    /// Absorbed dose in rads, rd (0.01 Gy; NIST SP 811, Appendix B; NIST HB 44, Appendix C), an
    /// [AbsorbedDose](crate::quantities::AbsorbedDose): the symbol is "rd", not "rad", which is the radian's
    /// ([Radian]).
    #[cfg(feature = "nuclear")]
    pub struct Rad = "rd" (long "rad" plural "rads", ucum "RAD"), [m 2, s -2] quantity crate::quantities::AbsorbedDose, Pow10(-2);

    /// Dose equivalent in rems, rem (0.01 Sv; NIST SP 811, Appendix B; NIST HB 44, Appendix C): the SI's dose
    /// equivalent H = Q·D, a bare [Sievert]'s quantity, [DoseEquivalent](crate::quantities::DoseEquivalent), not
    /// ICRP's [EquivalentDose] or [EffectiveDose].
    #[cfg(feature = "nuclear")]
    pub struct Rem = "rem" (long "rem", ucum "REM"), [m 2, s -2] quantity crate::quantities::DoseEquivalent, Pow10(-2);

    /// Exposure in röntgens, R (2.58·10⁻⁴ C/kg exactly, SI Brochure, 9th ed., table 8), an
    /// [Exposure](crate::quantities::Exposure): not an absorbed dose or a dose equivalent, though all three were once
    /// confused.
    #[cfg(feature = "nuclear")]
    pub struct Roentgen = "R" (long "roentgen", ucum "R"), [kg -1, s 1, a 1] quantity crate::quantities::Exposure, Exact(258 / 1, pow10 -6);

    /// The Julian year, a (365.25 d, 31 557 600 s exactly; IAU): the astronomical year, what "a", "ka", "Ma" and
    /// "Ga" mean in the literature. Not a calendar year: [GregorianYear] is the civil calendar's, 365.2425 d, and
    /// [TropicalYearNubase2020] is NUBASE2020's own value for half-lives, 365.2422 d. A bare "year" is refused
    /// (rule 5): each of the three has its own name, and q! refuses even the bare symbol "a", naming this and
    /// [GregorianYear], since the two share its stem; write the type, `q!(5 JulianYear)`.
    #[cfg(feature = "nuclear")]
    pub struct JulianYear = "a" (long "year (Julian)" plural "years (Julian)", ucum "a_j"), [s 1], Exact(31557600 / 1);

    /// The Gregorian calendar year, "a (Gregorian)" (365.2425 d, 31 556 952 s exactly): the civil calendar's mean
    /// year over its 400-year leap cycle, apart from the astronomical [JulianYear] and NUBASE2020's
    /// [TropicalYearNubase2020]. q! takes it only as a type or a quoted string, `q!(5 "a (Gregorian)")`: the
    /// symbol's own stem, "a", is [JulianYear]'s too, so q! refuses it bare.
    #[cfg(feature = "nuclear")]
    pub struct GregorianYear = "a (Gregorian)" (long "year (Gregorian)" plural "years (Gregorian)", ucum "a_g"), [s 1], Exact(31556952 / 1);

    /// NUBASE2020's year, "y (NUBASE2020)" (365.2422 d, 31 556 926.08 s; Kondev et al., Chinese Phys. C 45, 030001,
    /// 2021, §2.3): the tropical year as NUBASE2020 adopts it for half-lives, measured, not defined, so its scale
    /// carries the source: not the astronomical [JulianYear] or the civil [GregorianYear]. NUBASE2020 itself prints
    /// "= 31 556 926 s" beside it, 0.08 s short of 365.2422 d; this unit takes the day count. q! refuses the bare
    /// stem "y" too (no other reading needs it, but a qualified symbol picks no bare default): write the type,
    /// `q!(5 TropicalYearNubase2020)`, or the quoted symbol, `q!(5 "y (NUBASE2020)")`.
    #[cfg(feature = "nuclear")]
    pub struct TropicalYearNubase2020 = "y (NUBASE2020)" (long "year (NUBASE2020)" plural "years (NUBASE2020)", ucum "a_t"), [s 1], Exact(3155692608 / 100), conventional("NUBASE2020", 2021);

    // Dimensionless

    /// A fraction: a duty cycle, a probability, a scale factor, an efficiency (dimensionless, 1). 0.5 is half, not a
    /// level in decibels. Written with `%`, `‰`, `ppm`, `ppb` for `Centi`, `Milli`, `Micro`, `Nano`.
    ///
    /// A quantity times a ratio is the same quantity (48 V · 0.5 = 24 V), but the operator keeps the written form, as
    /// every product does: `Fixed<Volt, ..> * Fixed<Ratio, ..>` is a `Fixed<Times<Volt, Ratio>, ..>` and `Exact<Volt> *
    /// Exact<Ratio>` an `Exact<Times<Volt, Ratio>>`. Both `convert` back to `Volt`, exactly. An `Exact` also has the
    /// step that keeps its unit, `scaled`. A `Mul<Exact<Ratio>>` that kept it can't be written: it would overlap
    /// `Exact<U> * Exact<U2>`.
    ///
    /// ```
    /// # #[cfg(feature = "electrical")] {
    /// use exact_units::{Exact, Fixed, prefix::Milli, units::{Ratio, Volt}};
    ///
    /// // Fixed: the product converts to Volt
    /// let v = Fixed::<Volt, Milli, i32>::new(48_000);
    /// let half = Fixed::<Ratio, Milli, i32>::new(500);
    /// assert_eq!((v * half).convert::<Volt, Milli, i32>(), Some(Fixed::new(24_000)));
    ///
    /// // Exact: scaled keeps Volt, the product converts to it
    /// let v = Exact::<Volt>::int(48);
    /// let half = Exact::<Ratio>::new(1, 2);
    /// assert_eq!(v.scaled(half), Some(Exact::int(24)));
    /// assert_eq!((v * half).unwrap().convert::<Volt>(), Some(Exact::int(24)));
    /// # }
    /// ```
    #[cfg(feature = "dimensionless")]
    pub struct Ratio = "" (long "ratio"), [];

    /// The number ln 2 as a unit, dimensionless: `Exact<Ln2>::int(3)` is exactly 3·ln 2. A decay constant λ = ln 2/T½ is
    /// an `Exact<Times<Ln2, Per<Ratio, Second>>>` holding 1/T½, so ln 2 stays exact in the type and `ln 2 · a + b` (two
    /// different units) doesn't compile. `convert` between an `Ln2` unit and a [Ratio] one doesn't compile, as the factor ln 2 is no fraction.
    ///
    /// ```
    /// use exact_units::{Exact, units::{Ln2, Ratio, Second}};
    ///
    /// // λ = ln 2 / T½ for T½ = 4 s: 1/4 of ln 2 per second
    /// let t_half = Exact::<Second>::int(4);
    /// let lambda = (Exact::<Ln2>::int(1) / t_half).unwrap();
    /// assert_eq!(lambda.get(), Exact::<Ratio>::new(1, 4).get());
    /// // a whole number of ln 2 per whole number of ln 2 is a plain ratio
    /// assert_eq!(
    ///     (Exact::<Ln2>::int(3) / Exact::<Ln2>::int(2)).unwrap().convert::<Ratio>(),
    ///     Some(Exact::new(3, 2)),
    /// );
    /// ```
    ///
    /// Adding a multiple of ln 2 to a plain number has no exact form, and neither does the conversion, so neither compiles:
    ///
    /// ```compile_fail
    /// use exact_units::{Exact, units::{Ln2, Ratio}};
    ///
    /// let _ = Exact::<Ln2>::int(1) + Exact::<Ratio>::int(1);
    /// ```
    ///
    /// ```compile_fail
    /// use exact_units::{Exact, units::{Ln2, Ratio}};
    ///
    /// let _ = Exact::<Ln2>::int(1).convert::<Ratio>();
    /// ```
    #[cfg(feature = "dimensionless")]
    pub struct Ln2 = "ln 2", [], Exact(1 / 1, ln2 1);

    /// The number ln 10 as a unit, dimensionless: the same as [Ln2] for a natural log of ten, as in a level in nepers
    /// from one in bels.
    #[cfg(feature = "dimensionless")]
    pub struct Ln10 = "ln 10", [], Exact(1 / 1, ln10 1);

    // Information

    /// Information in bits, bit: the base of information, so a size never mixes with a [Ratio] or a count of things.
    #[cfg(feature = "information")]
    pub struct Bit = "bit" (long "bit", ucum "bit", prefixes decimal_and_binary), base;

    /// Information in nibbles, nibble (4 [Bit]): a hex digit, a BCD digit, a 4-bit field. Not to be confused with
    /// shrink_wrap's `Nibble`, the 4-bit storage a `Fixed` may hold its number in.
    #[cfg(feature = "information")]
    pub struct Nibble = "nibble" (long "nibble"), [bit 1], Exact(4 / 1);

    /// Information in bytes, B (8 [Bit]): a data size, a buffer's capacity, an offset. A rate is `Per<Byte, Second>`.
    #[cfg(feature = "information")]
    pub struct Byte = "B" (long "byte", ucum "By", prefixes decimal_and_binary), [bit 1], Exact(8 / 1);

    /// Information in 16-bit halfwords, halfword (2 [Byte]): Arm's halfword, a 16-bit register, bus or DMA transfer.
    #[cfg(feature = "information")]
    pub struct Halfword = "halfword" (long "halfword"), [bit 1], Exact(16 / 1);

    /// Information in 32-bit words, word (4 [Byte]): flash and RAM sizes of a 32-bit MCU.
    #[cfg(feature = "information")]
    pub struct Word = "word" (long "word"), [bit 1], Exact(32 / 1);

    /// Information in 64-bit doublewords, doubleword (8 [Byte]): Arm's doubleword, the program width of an STM32G0's
    /// or L4's flash, a 64-bit DMA or bus transfer.
    #[cfg(feature = "information")]
    pub struct Doubleword = "doubleword" (long "doubleword"), [bit 1], Exact(64 / 1);

    // Counting: each marker is a base dimension of its own (a distinguished base, named by its crate and marker name), so
    // samples don't add to bytes, and become bytes only through a `Per<Byte, Sample>`. An API that counts something else
    // declares its own marker with a `base` line of `unit!` (`exact_units::base!(Name)` is its id), see [Unit].

    /// A count of things, item: a queue's length, presses, repeats, where no marker below names what is counted.
    #[cfg(feature = "counting")]
    pub struct Item = "item" (long "item"), base;

    /// A count of samples, sample: an ADC's, a logic analyzer's; a sample rate is `Per<Sample, Second>`.
    #[cfg(feature = "counting")]
    pub struct Sample = "sample" (long "sample"), base;

    /// A count of frames, frame (a bus's, a video's).
    #[cfg(feature = "counting")]
    pub struct Frame = "frame" (long "frame"), base;

    /// A count of pixels, px: a picture's width, height or position in a pixel space, or a display's.
    #[cfg(feature = "counting")]
    pub struct Pixel = "px" (long "pixel"), base;

    /// A count of density-independent pixels, dip: a UI's own length unit (egui's "point"), scaled to [Pixel]s only
    /// at run time, by the display's own pixels-per-point, so it has no fixed conversion and is a dimension of its
    /// own. Named apart from the typographic point, [PointDtp] or [PointPrinters] (`customary`), 1/72 in or near it,
    /// so the two symbols and names are never confused.
    #[cfg(feature = "counting")]
    pub struct Dip = "dip" (long "density-independent pixel" plural "density-independent pixels"), base;

    /// A count of packets, packet.
    #[cfg(feature = "counting")]
    pub struct Packet = "packet" (long "packet"), base;

    /// A count of lines, line: of a text, a file, a log.
    #[cfg(feature = "counting")]
    pub struct Line = "line" (long "line"), base;

    /// A count of rows, row: of a table, a grid, a report.
    #[cfg(feature = "counting")]
    pub struct Row = "row" (long "row"), base;

    /// A count of records, record: of a store, a file format, a ring buffer.
    #[cfg(feature = "counting")]
    pub struct Record = "record" (long "record"), base;

    /// A count of entries, entry: of a log, a list, a directory, a table of contents.
    #[cfg(feature = "counting")]
    pub struct Entry = "entry" (long "entry" plural "entries"), base;

    /// A count of cycles, cycle: clock cycles, time quanta; time only with a clock (`Per<Cycle, Second>`).
    #[cfg(feature = "counting")]
    pub struct Cycle = "cycle" (long "cycle"), base;

    /// A count of blocks, block: of a block device, whose size differs per device (bytes through `Per<Byte, Block>`).
    #[cfg(feature = "counting")]
    pub struct Block = "block" (long "block"), base;

    /// A count of sectors, sector: of a flash or a disk (bytes through `Per<Byte, Sector>`).
    #[cfg(feature = "counting")]
    pub struct Sector = "sector" (long "sector"), base;

    /// A count of chunks, chunk: of a transfer or a file format (bytes through `Per<Byte, Chunk>`).
    #[cfg(feature = "counting")]
    pub struct Chunk = "chunk" (long "chunk"), base;

    /// A count of characters, char: of a UART line (an idle time in characters).
    #[cfg(feature = "counting")]
    pub struct Char = "char" (long "char"), base;

    /// A count of raw codes of a converter, code: an ADC's or DAC's output before scaling (LSB).
    #[cfg(feature = "counting")]
    pub struct Code = "code" (long "code"), base;

    /// A count of events, event: occurrences counted as such, errors, stalls, overruns, retries.
    #[cfg(feature = "counting")]
    pub struct Event = "event" (long "event"), base;

    /// A count of pulses, pulse: of an encoder, a flow meter, a pulse output.
    #[cfg(feature = "counting")]
    pub struct Pulse = "pulse" (long "pulse"), base;

    /// A count of ticks, tick: of a timer or an OS tick, time only with its rate (`Per<Tick, Second>`).
    #[cfg(feature = "counting")]
    pub struct Tick = "tick" (long "tick"), base;

    /// A count of channels, channel: of an ADC, a DAC, a logic analyzer, a signal generator; `Index<Channel, u8>` is
    /// one of them.
    #[cfg(feature = "counting")]
    pub struct Channel = "channel" (long "channel"), base;

    /// A count of pins, pin: of a GPIO port or a chip; `Index<Pin, u8>` is one of them.
    #[cfg(feature = "counting")]
    pub struct Pin = "pin" (long "pin"), base;

    /// A count of steps, step: of a plan, a procedure, an update; a stepper motor's steps.
    #[cfg(feature = "counting")]
    pub struct Step = "step" (long "step"), base;

    /// A count of segments, segment: of a ring buffer, a log, a file, a route.
    #[cfg(feature = "counting")]
    pub struct Segment = "segment" (long "segment"), base;

    /// A count of sessions, session: of a recorder, a connection, a login.
    #[cfg(feature = "counting")]
    pub struct Session = "session" (long "session"), base;

    /// A count of boots, boot: a device's starts, a boot counter.
    #[cfg(feature = "counting")]
    pub struct Boot = "boot" (long "boot"), base;

    /// A count of operations, op: of a bus transaction (an I2C write then read is two), a batch.
    #[cfg(feature = "counting")]
    pub struct Operation = "op" (long "operation"), base;

    /// A count of arguments, arg: of a call or a command; `Index<Argument, u8>` names the one an error is about.
    #[cfg(feature = "counting")]
    pub struct Argument = "arg" (long "argument"), base;

    /// A count of filters, filter: a CAN controller's acceptance filters, a packet filter's rules.
    #[cfg(feature = "counting")]
    pub struct Filter = "filter" (long "filter"), base;

    /// A count of FIFOs, fifo: a peripheral's receive or transmit queues.
    #[cfg(feature = "counting")]
    pub struct Fifo = "fifo" (long "fifo"), base;

    /// A count of buffers, buffer: a peripheral's dedicated message buffers, a pool's.
    #[cfg(feature = "counting")]
    pub struct Buffer = "buffer" (long "buffer"), base;

    /// A count of time quanta, tq: a CAN bit's segments, a bit time's unit, time only with the quantum's length
    /// (`Per<Cycle, TimeQuantum>` clock cycles each).
    #[cfg(feature = "counting")]
    pub struct TimeQuantum = "tq" (long "time quantum" plural "time quanta"), base;

    /// A count of scans, scan: one reading of every channel of a multi-channel converter, a sample of each.
    #[cfg(feature = "counting")]
    pub struct Scan = "scan" (long "scan"), base;

    /// A count of calendar months, month: 1 to 12 within a year (an index marker, as [Day] is for the day of the month); a month has no fixed length in seconds, so it has no scale to [Second].
    #[cfg(feature = "counting")]
    pub struct Month = "month" (long "month"), base;

    /// A count of interfaces, interface: a device's controllers or ports of one bus (CAN, SPI, I2C, UART), `Index<Interface, u8>`
    /// names the one a call is about.
    #[cfg(feature = "counting")]
    pub struct Interface = "interface" (long "interface"), base;

    /// A count of retries, retry: how often one operation was repeated, a command resent while a card or bus is busy.
    #[cfg(feature = "counting")]
    pub struct Retry = "retry" (long "retry" plural "retries"), base;

    /// A count of requests, request: calls outstanding at once, a window's in-flight limit.
    #[cfg(feature = "counting")]
    pub struct Request = "request" (long "request"), base;
}

// Compound

/// `A / B`, a unit outside the named list: `Per<Torque, AngularVelocity>` is N·m/(rad/s). Not normalized,
/// `Per<Meter, Second>` is not [Speed] (convert with `to_si_f64` / `from_f32`).
///
/// A quotient of one dimension keeps it as its quantity ([QuantityExpr::RatioOf]): `Per<Volt, Volt>` is a voltage gain,
/// which doesn't convert to `Per<Ampere, Ampere>` or a [Ratio] (`as_ratio` is the step), and has a level in dB
/// (`to_db`).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Per<A, B> {
    _a: PhantomData<A>,
    _b: PhantomData<B>,
}

/// `A · B`, a unit outside the named list: `Times<AngularVelocity, AngularVelocity>` is (rad/s)·(rad/s).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Times<A, B> {
    _a: PhantomData<A>,
    _b: PhantomData<B>,
}

/// `√U`, the square root of a unit: an amplitude spectral density in V/√Hz is `Per<Volt, Sqrt<Hertz>>`. Its
/// dimension has half exponents ([Exp](crate::Exp)): V/√Hz is kg·m²·s⁻⁵ᐟ²·A⁻¹. `Sqrt<Sqrt<U>>` of a unit with an odd
/// exponent doesn't compile (a quarter isn't an [Exp](crate::Exp)).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Sqrt<U> {
    _u: PhantomData<U>,
}

/// A compile error for a compound unit of more than [MAX_UNIT_DEPTH] levels, where its tree is used: a unit deeper
/// than any reader follows.
const fn check_depth(levels: usize) {
    assert!(
        levels <= MAX_UNIT_DEPTH,
        "a unit tree of more than MAX_UNIT_DEPTH (32) levels: no reader follows it"
    );
}

/// Levels of a compound unit over parts of `a` and `b` levels.
const fn deeper(a: usize, b: usize) -> usize {
    let below = if a > b { a } else { b };
    below.saturating_add(1)
}

impl<U: Unit> Unit for Sqrt<U> {
    const DIM: Dim<'static> = Self::EXPR.dim();
    const QUANTITY: QuantityExpr<'static> = U::QUANTITY.sqrt(Self::DIM);
    type Bare = Self;
    const DEPTH: usize = deeper(U::DEPTH, 0);
    const EXPR: &'static UnitExpr = {
        check_depth(Self::DEPTH);
        &UnitExpr::Sqrt(U::EXPR)
    };
    #[cfg(feature = "shrink_wrap")]
    const SI_EXPR: &'static SIExpr<'static> = {
        check_depth(Self::DEPTH);
        &SIExpr::Sqrt(RefBox::Ref { value: U::SI_EXPR })
    };
}

/// A unit of plane angle (rad¹ and its dimension's quantity): [Radian], [Degree], [Turn], or an API's own angle
/// unit. What [Phase] wraps, and what the named steps `as_phase` and `electrical` start from.
pub trait PlaneAngle: Unit {}

#[cfg(feature = "angle")]
impl PlaneAngle for Radian {}
#[cfg(feature = "angle")]
impl PlaneAngle for Degree {}
#[cfg(feature = "angle")]
impl PlaneAngle for Turn {}

/// The unit `U` measuring the quantity `Q`: `Fixed<Of<Height, Meter>, Milli, u16>` is a height in mm. Same
/// dimension, scale and symbol as `U` (its [UnitExpr] and its `SIExpr` are `U`'s), its quantity `Q`
/// ([quantity](mod@crate::quantity) has the rules): a height converts to a length, not to a width; a length becomes a
/// height by the named step [as_quantity](crate::Fixed::as_quantity).
///
/// `Q` has `U`'s dimension and is reached from `U`'s own quantity
/// ([reaches](crate::QuantityExpr::reaches)), else the type is a compile error where it is used: an
/// `Of<Activity, Hertz>` would be a back door between two kinds.
///
/// ```
/// # #[cfg(feature = "mechanical")] {
/// use exact_units::{Fixed, prefix::{Micro, Milli}, quantities::Height, units::{Meter, Of}};
///
/// let h = Fixed::<Of<Height, Meter>, Milli, u16>::new(1750);
/// // up the tree is implicit: a height is a length
/// assert_eq!(h.convert::<Meter, Micro, u32>(), Some(Fixed::new(1_750_000)));
/// # }
/// ```
///
/// A width is not a height:
///
/// ```compile_fail
/// use exact_units::{Fixed, prefix::Milli, quantities::{Height, Width}, units::{Meter, Of}};
/// let w = Fixed::<Of<Width, Meter>, Milli, u16>::new(400);
/// let _ = w.convert::<Of<Height, Meter>, Milli, u16>();
/// ```
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Of<Q, U> {
    _q: PhantomData<Q>,
    _u: PhantomData<U>,
}

impl<Q: QuantitySpec, U: Unit> Unit for Of<Q, U> {
    const DIM: Dim<'static> = {
        assert!(
            Q::DEF.dim.same_typed(U::DIM),
            "Of<Q, U>: the quantity Q has another dimension than the unit U"
        );
        assert!(
            U::QUANTITY.reaches_typed(Q::DEF),
            "Of<Q, U>: U's own quantity doesn't reach Q (a sibling, or another kind)"
        );
        U::DIM
    };
    const QUANTITY: QuantityExpr<'static> = {
        let _ = Self::DIM;
        QuantityExpr::of::<Q>()
    };
    type Bare = U::Bare;
    const DEPTH: usize = U::DEPTH;
    const EXPR: &'static UnitExpr = U::EXPR;
    #[cfg(feature = "shrink_wrap")]
    const SI_EXPR: &'static SIExpr<'static> = U::SI_EXPR;
}

/// A phase angle in the angle unit `A`, `Of<PhaseAngle, A>`: the argument of a phasor, an NCO's phase, a motor's
/// electrical angle. Same dimension, scale and symbol as `A`, but a [PhaseAngle](crate::quantities::PhaseAngle), a
/// kind of its own, so it isn't a mechanical angle: `Phase<Turn>` converts to `Phase<Degree>`, not to [Turn]. The
/// steps between them are named: `as_phase` and `as_plane_angle` (the same number), and `electrical(pole_pairs)`
/// from a motor's mechanical angle to its electrical angle, the phase a field-oriented control's Park transform
/// takes.
///
/// ```
/// # #[cfg(feature = "angle")] {
/// use exact_units::{Bam16, Fixed, PhaseBam16, prefix::One, units::{Degree, Phase, Turn}};
///
/// let half = Fixed::<Phase<Turn>, One, f32>::bounded(0.5);
/// assert_eq!(half.convert::<Phase<Degree>, One, f32>(), Some(Fixed::<_, _, f32>::bounded(180.0)));
/// // a rotor at 0.3 turn with 7 pole pairs is at 2.1 turns electrical, 0.1 turn of phase
/// let mechanical: Bam16 = exact_units::fixed!(0.3, NearestEven);
/// let phase: PhaseBam16 = mechanical.electrical(7);
/// assert_eq!(phase.get(), 19661u16.wrapping_mul(7));
/// # }
/// ```
pub type Phase<A> = Of<crate::quantities::PhaseAngle, A>;

/// Energy density in joules per cubic meter, J/m³: an [EnergyDensity](crate::quantities::EnergyDensity), so not a
/// pressure, though [Pascal] has its dimension. `Per<Joule, Volume>` becomes one only by
/// `as_quantity::<EnergyDensity>()`.
#[cfg(feature = "mechanical")]
pub type EnergyDensity = Of<crate::quantities::EnergyDensity, Per<Joule, Volume>>;

/// A data rate in bits per second, bit/s: a link's, a bus's or a codec's. Of its own dimension (bit·s⁻¹), so it never
/// mixes with a symbol rate in [Baud] or a clock in [Hertz], and `convert`s exactly to and from [BytePerSecond].
/// `Fixed<BitPerSecond, Mega, u32>` writes `Mbit/s`, `Mebi` writes `Mibit/s`.
#[cfg(all(feature = "information", feature = "time"))]
pub type BitPerSecond = Per<Bit, Second>;

/// A data rate in bytes per second, B/s: a card's write speed, a stream's budget. `Fixed<BytePerSecond, Kibi, u32>`
/// writes `KiB/s`, `Kilo` writes `kB/s`; one B/s is 8 [BitPerSecond].
#[cfg(all(feature = "information", feature = "time"))]
pub type BytePerSecond = Per<Byte, Second>;

/// Absorbed dose rate in grays per second, Gy/s: the unit [GrayPerSecond] by the name of its quantity.
#[cfg(feature = "radiation")]
pub type AbsorbedDoseRate = GrayPerSecond;

/// Exposure to X and γ rays in coulombs per kilogram, C/kg: the unit [CoulombPerKilogram] by the name of its
/// quantity; the röntgen's, [Roentgen] with feature `nuclear`.
#[cfg(feature = "radiation")]
pub type Exposure = CoulombPerKilogram;

/// ICRP's equivalent dose H_T in sieverts, Sv: an [EquivalentDose](crate::quantities::EquivalentDose), not the SI's
/// dose equivalent H that a bare [Sievert] measures.
#[cfg(feature = "radiation")]
pub type EquivalentDose = Of<crate::quantities::EquivalentDose, Sievert>;

/// ICRP's effective dose E in sieverts, Sv: an [EffectiveDose](crate::quantities::EffectiveDose), what dose limits
/// are written in. Not the SI's dose equivalent H that a bare [Sievert] measures.
#[cfg(feature = "radiation")]
pub type EffectiveDose = Of<crate::quantities::EffectiveDose, Sievert>;

/// Kerma in grays, Gy: a [Kerma](crate::quantities::Kerma), not the absorbed dose a bare [Gray] measures.
#[cfg(feature = "radiation")]
pub type Kerma = Of<crate::quantities::Kerma, Gray>;

/// Entropy in joules per kelvin, J/K: an [Entropy](crate::quantities::Entropy), so not a [HeatCapacity], though both
/// are J/K. One becomes the other only by a named step (`as_entropy`, `as_heat_capacity`).
#[cfg(feature = "thermal")]
pub type Entropy = Of<crate::quantities::Entropy, HeatCapacity>;

/// A decay constant in s⁻¹, λ: a [DecayConstant](crate::quantities::DecayConstant), so not an activity or a
/// frequency, though [Becquerel] and [Hertz] are s⁻¹ too. λ·N is an activity by the named step `times_nuclei`; λ in
/// another time unit is `Of<DecayConstant, Per<Ratio, Hour>>`.
#[cfg(all(feature = "radiation", feature = "time", feature = "dimensionless"))]
pub type DecayConstant = Of<crate::quantities::DecayConstant, Per<Ratio, Second>>;

/// A count rate in counts per second, s⁻¹: a [CountRate](crate::quantities::CountRate), what a detector counts, so not
/// an activity. R/ε is one by the named step `over_efficiency`.
#[cfg(all(feature = "radiation", feature = "time", feature = "dimensionless"))]
pub type CountRate = Of<crate::quantities::CountRate, Per<Ratio, Second>>;

/// A reaction rate in reactions per second, s⁻¹: a [ReactionRate](crate::quantities::ReactionRate), σ·φ·N, so not an
/// activity or a frequency. The activity it saturates to is the named step `saturation_activity`.
#[cfg(all(feature = "radiation", feature = "time", feature = "dimensionless"))]
pub type ReactionRate = Of<crate::quantities::ReactionRate, Per<Ratio, Second>>;

/// A damping ratio, ζ: δ/ω₀ of a second-order system (x″ + 2ζω₀·x′ + ω₀²·x = 0), 1 at critical damping. A number
/// that is a [DampingRatio](crate::quantities::DampingRatio), so it isn't a plain [Ratio] or a [QualityFactor]
/// (Q = 1/(2ζ)): `damping_ratio` and `quality_factor` are the steps.
#[cfg(feature = "levels")]
pub type DampingRatio = Of<crate::quantities::DampingRatio, Ratio>;

/// A quality factor, Q: 1/(2ζ) of a second-order system, ω₀ over the half-power bandwidth. A number that is a
/// [QualityFactor](crate::quantities::QualityFactor), so it isn't a plain [Ratio] or a [DampingRatio].
#[cfg(feature = "levels")]
pub type QualityFactor = Of<crate::quantities::QualityFactor, Ratio>;

impl<A: Unit, B: Unit> Unit for Per<A, B> {
    const DIM: Dim<'static> = Self::EXPR.dim();
    const QUANTITY: QuantityExpr<'static> =
        A::QUANTITY.div_typed(A::DIM, B::QUANTITY, B::DIM, Self::DIM);
    type Bare = Self;
    const DEPTH: usize = deeper(A::DEPTH, B::DEPTH);
    const EXPR: &'static UnitExpr = {
        check_depth(Self::DEPTH);
        &UnitExpr::Div(A::EXPR, B::EXPR)
    };
    #[cfg(feature = "shrink_wrap")]
    const SI_EXPR: &'static SIExpr<'static> = {
        check_depth(Self::DEPTH);
        &SIExpr::Div(
            RefBox::Ref { value: A::SI_EXPR },
            RefBox::Ref { value: B::SI_EXPR },
        )
    };
}

impl<A: Unit, B: Unit> Unit for Times<A, B> {
    const DIM: Dim<'static> = Self::EXPR.dim();
    const QUANTITY: QuantityExpr<'static> =
        A::QUANTITY.mul_typed(A::DIM, B::QUANTITY, B::DIM, Self::DIM);
    type Bare = Self;
    const DEPTH: usize = deeper(A::DEPTH, B::DEPTH);
    const EXPR: &'static UnitExpr = {
        check_depth(Self::DEPTH);
        &UnitExpr::Mul(A::EXPR, B::EXPR)
    };
    #[cfg(feature = "shrink_wrap")]
    const SI_EXPR: &'static SIExpr<'static> = {
        check_depth(Self::DEPTH);
        &SIExpr::Mul(
            RefBox::Ref { value: A::SI_EXPR },
            RefBox::Ref { value: B::SI_EXPR },
        )
    };
}

/// The named unit of this crate called `name` (the marker's name, `"Volt"`), if its feature is enabled: what a
/// dynamic client needs to show a `Quantity<Volt>` it only knows from introspection data. [by_id] takes any crate's id.
#[must_use]
pub fn by_name(name: &str) -> Option<&'static UnitExpr> {
    let all = ALL.iter();
    #[cfg(feature = "customary")]
    let all = all.chain(CUSTOMARY);
    all.copied()
        .find(|expr| matches!(expr, UnitExpr::Named(def) if def.id.name == name))
}

/// The named unit of this crate with the identity `id`, if its feature is enabled; `None` for another crate's.
#[must_use]
pub fn by_id(id: crate::MarkerId<'_>) -> Option<&'static UnitExpr> {
    if id.crate_name != env!("CARGO_CRATE_NAME") {
        return None;
    }
    by_name(id.name)
}

/// This crate's named units that are enabled, as a [UnitTable]: what [by_id] finds, [ALL] and with `customary` its
/// units too, and its quantities, [quantities::ALL](crate::quantities::ALL).
#[derive(Copy, Clone, Debug)]
pub struct Table;

/// This crate's own units, the table a run-time `SIExpr` resolves built-in units through.
pub const TABLE: Table = Table;

impl UnitTable for Table {
    fn unit(&self, id: crate::MarkerId<'_>) -> Option<UnitDef<'_>> {
        by_id(id).and_then(UnitExpr::def).copied()
    }

    fn quantity(&self, id: crate::MarkerId<'_>) -> Option<crate::QuantityDef<'_>> {
        if id.crate_name != env!("CARGO_CRATE_NAME") {
            return None;
        }
        crate::quantities::ALL
            .iter()
            .find(|q| q.id.name == id.name)
            .map(|q| **q)
    }
}

/// Cycles per second are hertz: the counted [Cycle] and the hertz of a clock are different dimensions (Hz is s⁻¹),
/// so going from one to the other is this named step, never an implicit conversion.
#[cfg(all(feature = "counting", feature = "time"))]
impl<P, T: crate::Storage, B: crate::Bounds<T>> crate::Fixed<Per<Cycle, Second>, P, T, B> {
    /// The same number in Hz.
    pub fn to_hertz(self) -> crate::Fixed<Hertz, P, T, B> {
        crate::Fixed::new_unchecked(self.get())
    }
}

#[cfg(all(feature = "levels", feature = "time"))]
pub use crate::level::DampingCoefficient;
#[cfg(all(feature = "levels", feature = "counting"))]
pub use crate::level::LogarithmicDecrement;
#[cfg(all(feature = "levels", feature = "chemical"))]
pub use crate::level::MolarAbsorptivity;
#[cfg(all(feature = "levels", feature = "mechanical"))]
pub use crate::level::{DecadicAttenuation, LinearAttenuation};
#[cfg(feature = "levels")]
pub use crate::level::{Level, Loss, LossLevel};
