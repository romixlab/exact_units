---
level: advanced
---

# Writing values at run time

A typed value writes itself: `Exact<Volume>` and `Fixed<Volt, Milli, i16>` know their unit at compile time. A viewer, a log reader or a plotting tool knows neither the value nor the unit until it runs: it reads a float from a file and a unit from a header or the wire. The module `exact_units::format` writes such a value by the same rules as the typed values, so that $61.3 \cdot 10^{-6}\,\unit{m^3}$ reads `61.3 cm³` wherever it is shown.

## A value and its unit

A `Format` says how a value is written, and `Format::value` takes the value and its unit. The unit is any unit tree: the `EXPR` of a unit marker, an entry of `units::ALL`, a unit the `Registry` read from text, or an `SIExpr` from the wire. The value is an `f64`, an `f32`, an integer or an exact `Fraction`.

```rust
use exact_units::format::Format;
use exact_units::units::{self, Volume};
use exact_units::{Registry, Unit};

let f = Format::new();
assert_eq!(f.value(61.3e-6, &Volume::EXPR).to_string(), "61.3 cm³");

// a unit known only by its symbol
let tables = [units::ALL];
let registry = Registry::new(&tables);
let unit = registry.parse_unit("m²/s", None).unwrap();
assert_eq!(f.value(3e-6, &unit).to_string(), "3 mm²/s");
```

`Format::new` writes every digit, so that the text reads back as the same value: a float's shortest decimal that reads back as that float, and a fraction's exact decimal. The `Registry` and `str::parse` both read what it writes:

```rust
use exact_units::format::Format;
use exact_units::units::{self, Area};
use exact_units::{Exact, Registry, Unit};

let text = Format::new().value(-740.1e-6, &Area::EXPR).to_string();
assert_eq!(text, "-740.1 mm²");
let tables = [units::ALL];
let back: Exact<Area> = Registry::new(&tables).parse(&text).unwrap();
assert_eq!(back, Exact::new(-7401, 10_000_000));
assert_eq!(text.parse::<Exact<Area>>().unwrap(), back);
```

A viewer that knows only a value's dimension asks the `Registry` for its coherent unit. `Registry::coherent` returns the first named unit of its tables with that dimension, no scale and no quantity of its own, such as `N` or `m²/s`. A unit that names a kind of its own, such as `Gy`, `Bq` or `Hz`, never stands for a bare dimension, so the result is otherwise the product of base units: `m²/s²`, `s⁻¹`.

```rust
use exact_units::format::Format;
use exact_units::units::{self, Newton};
use exact_units::{Registry, Unit};

let tables = [units::ALL];
let force = Registry::new(&tables).coherent(<Newton as Unit>::DIM).unwrap();
assert_eq!(Format::new().value(0.0125, &force).to_string(), "12.5 mN");
```

A unit read from text keeps the prefixes it was written with, and a unit tree has no prefixed leaf. `ParsedUnit::unprefixed` takes them out and returns their factor, so that the formatter can choose a prefix again: `km/ms` becomes `m/s` and $10^6$.

## The prefix

A prefix binds to the unit's first factor, and that factor's power applies to the prefix too: `mm²` is $(10^{-3}\,\unit{m})^2 = 10^{-6}\,\unit{m^2}$, and `cm³` is $10^{-6}\,\unit{m^3}$ (SI Brochure, 9th edition, section 3). The formatter chooses the prefix that puts the leading digit from 1 to 999, by these steps:

1. It tries the prefixes by thousands (milli, micro, kilo and the others) on the first factor, and centi on a power of the metre (`cm²`, `cm³`, `cm⁻¹`), where centi is in common use.
2. Where both kinds fit, it takes the prefix by thousands: $7.4 \cdot 10^{-4}\,\unit{m^2}$ is `740 mm²`, not `7.4 cm²`.
3. Where none fits, it takes the closest, and on a tie the one that writes a fraction: $0.5\,\unit{m^2}$ is `0.5 m²`, not `5000 cm²`.
4. A first factor that takes no prefix gets none: `kg·m²` (the kilogram has one already), `g_n` and `min`.

```rust
use exact_units::format::Format;
use exact_units::units::{Area, MomentOfInertia, StandardGravity, Torque, Volume, VolumetricFlow};
use exact_units::Unit;

let f = Format::new();
assert_eq!(f.value(2.5e-3, &Area::EXPR).to_string(), "25 cm²");
assert_eq!(f.value(3.2e6, &Area::EXPR).to_string(), "3.2 km²");
assert_eq!(f.value(0.5, &Area::EXPR).to_string(), "0.5 m²");
assert_eq!(f.value(4.2e-9, &Volume::EXPR).to_string(), "4.2 mm³");
assert_eq!(f.value(61.3e-6, &VolumetricFlow::EXPR).to_string(), "61.3 cm³/s");
assert_eq!(f.value(0.0125, &Torque::EXPR).to_string(), "12.5 mN·m");
assert_eq!(f.value(0.0125, &MomentOfInertia::EXPR).to_string(), "0.0125 kg·m²");
assert_eq!(f.value(0.0125, &StandardGravity::EXPR).to_string(), "0.0125 g_n");
```

A value keeps the unit it comes with. A volume in cubic metres stays in cubic metres, `61.3 cm³` and never `61.3 mL`. A value in litres has the unit `Litre`, which takes the litre's prefixes: `61.3 mL`. `Exact`'s `{}` and `Exact::auto_prefix` choose the prefix by the same steps.

`Format::prefix` sets the prefix by hand instead. It is a scale on the whole unit, as `Exact::in_prefix` takes it: `Prefix::Micro` on `m²` writes `mm²`. A prefix that the unit takes only in parentheses, such as milli on `m²`, writes the value in the unit itself, because the `Registry` reads no prefix in parentheses.

## Digits

`Digits` says how many digits a value gets: `All`, a number of `Decimals` after the point, or a number of `Significant` digits. The rounding is to the nearest and a tie to even, on the exact value of the number: for a float that is its binary value, not a decimal near it. A value that rounds to zero is written without a sign.

```rust
use exact_units::format::{Digits, Format};
use exact_units::units::Meter;
use exact_units::Unit;

let four = Format::new().digits(Digits::significant(4));
assert_eq!(four.value(1234.56, &Meter::EXPR).to_string(), "1.235 km");
assert_eq!(four.value(9.9996, &Meter::EXPR).to_string(), "10.00 m");
assert_eq!(four.value(0.0, &Meter::EXPR).to_string(), "0.000 m");
let two = Format::new().digits(Digits::Decimals(2));
assert_eq!(two.value(-0.001, &Meter::EXPR).to_string(), "-1.00 mm");
// a formatter's precision is a number of decimals
assert_eq!(format!("{:.1}", Format::new().value(0.0125, &Meter::EXPR)), "12.5 mm");
```

## One prefix for a range

An axis, a lane of a plot or a column of a table shows many values, and they read best in one prefix with the same number of decimals. `Format::over` fixes both from the ends of the range. The prefix comes from the end of the larger magnitude, and `Significant` digits become the decimals that this end has. Every value is then written alike, small ones too.

```rust
use exact_units::format::{Digits, Format};
use exact_units::units::Speed;
use exact_units::Unit;

let lane = Format::new().digits(Digits::significant(3)).over(&Speed::EXPR, -0.8, 0.8);
assert_eq!(lane.value(0.7, &Speed::EXPR).to_string(), "700 mm/s");
assert_eq!(lane.value(0.0012, &Speed::EXPR).to_string(), "1 mm/s");
// the unit alone, for the axis title
assert_eq!(lane.unit(&Speed::EXPR).to_string(), "mm/s");
```

## Columns whose digits stay in place

Numbers in a column, or a value that changes under a cursor, are easier to read when their digits stay in place. `Format::width` gives every number a slot for its sign and a number of integer digits. The digits that a value doesn't use are filled with figure spaces (U+2007, as wide as a digit in a font whose digits have one width) or with zeros. `Format::over` takes the number of integer digits from the range. `Minus::Sign` writes U+2212, the typeset minus, which is as wide as a digit in most fonts, where `-` is narrower.

```rust
use exact_units::format::{Digits, FIGURE_SPACE, Format, Minus, Pad};
use exact_units::units::Area;
use exact_units::Unit;

let lane = Format::new()
    .digits(Digits::significant(3))
    .minus(Minus::Sign)
    .width(0, Pad::FigureSpace)
    .over(&Area::EXPR, -5e-4, 5e-4);
let s = FIGURE_SPACE;
assert_eq!(lane.value(4e-4, &Area::EXPR).to_string(), format!("{s}400 mm²"));
assert_eq!(lane.value(-7.4e-5, &Area::EXPR).to_string(), format!("{s}−74 mm²"));
assert_eq!(lane.value(5e-6, &Area::EXPR).to_string(), format!("{s}{s}{s}5 mm²"));
```

The text still reads back: `str::trim` removes figure spaces, and every reader of this crate takes U+2212 as a minus. The formatter's own width, fill, alignment, `+` and `0` options apply to the whole field, the unit included, as they do for `Fixed`'s `{:#}`.
