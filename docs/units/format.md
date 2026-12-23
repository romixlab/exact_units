---
level: advanced
---

# Writing values at run time

A typed value writes itself: `Exact<Volume>` and `Fixed<Volt, Milli, i16>` know their unit at compile time. A viewer, a log reader or a plotting tool knows neither the value nor the unit until it runs: it reads a float from a file and a unit from a header or the wire. The module `exact_units::format` writes such a value by the same rules as the typed values, so that $61.3 \cdot 10^{-6}\,\unit{m^3}$ reads `61.3 cm³` wherever it is shown.

## A value and its unit

A `Format` says how a value is written, and `Format::value` takes the value and its unit. The unit is any unit tree: the `EXPR` of a unit marker, an entry of `units::ALL`, a unit the `Registry` read from text, or an `SIExpr` from the wire. The value is an `f64`, an `f32`, an integer or an exact `Fraction`. An `f32` has its own shortest digits: `0.1_f32` is `0.1`.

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
4. A first factor that takes no prefix gets none: `kg·m²` (the kilogram has one already), `g_n` and `min`. Nor does a unit known by its symbol alone, a `Tree` leaf without names: nothing says which prefixes it takes, and an unknown `g` written `12.5 mg` might be standard gravity.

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

## Units a person reads

A settings window or a status line shows one value at a time to a person, who reads `1 d` faster than `86.4 ks` and `8 GiB` faster than `8.589934592 GB`. `Format::readable` asks for that. It compares the prefix chosen above with a few other forms and takes the one whose number has the fewest decimals. A repeating decimal never wins. On a tie it takes the larger unit, and between a decimal and a binary prefix the decimal one.

- A unit that takes binary prefixes (`B`, `bit`, `B/s`) may also be written in kibi to tebi, where that puts the number from 1 to under 1024. 4096 bytes are `4 KiB`; 1500 bytes stay `1.5 kB`, since 1.46484375 KiB has more decimals.
- The second, from a minute up, may also be written in minutes, hours or days, and never in a prefix above the second. 600 s is `10 min`, 5400 s `90 min` (1.5 h has a decimal more), and 1000 s stays `1000 s`, since 16.[6] min repeats. Below a minute, the prefix is chosen as above: `250 ms`.

This is the one place where a value leaves the unit it comes with: the minute is another unit of the same dimension, and the value is converted to it exactly. The `Registry` reads every form back to the same value. A prefix set by hand or fixed for a range is written as it is, since a column keeps one unit for every row.

```rust
use exact_units::format::Format;
use exact_units::units::{Byte, Second};
use exact_units::Unit;

let f = Format::new().readable();
assert_eq!(f.value(86_400, &Second::EXPR).to_string(), "1 d");
assert_eq!(f.value(5_400, &Second::EXPR).to_string(), "90 min");
assert_eq!(f.value(1_000, &Second::EXPR).to_string(), "1000 s");
assert_eq!(f.value(0.25, &Second::EXPR).to_string(), "250 ms");
assert_eq!(f.value(8_589_934_592_i64, &Byte::EXPR).to_string(), "8 GiB");
assert_eq!(f.value(1_500, &Byte::EXPR).to_string(), "1.5 kB");
assert_eq!(Format::new().value(86_400, &Second::EXPR).to_string(), "86.4 ks");
```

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

## A power of ten after the digits

Where no prefix puts the leading digit from 0.001 to under a million, the number gets a power of ten by thousands after its digits instead of a long decimal: `1e−6 °`, `25e6 min`. That is so for a unit that takes no prefix, for a value past the largest or smallest prefix, and for a value without a unit, `format::NoUnit`, which takes no prefix at all. `Minus::Sign` writes the minus of the exponent as U+2212 too. A value that rounds to zero gets no power of ten, and nor does a value of every digit (`Digits::All`) whose decimal repeats. A prefix set by hand writes the number as it is, without one, and so does `Exact`'s `{}`. `Format::exponent_for` says which power a value gets, 0 for none. Every reader of this crate reads the text back, U+2212 in the exponent included.

```rust
use exact_units::format::{Digits, Format, Minus, NoUnit};
use exact_units::Prefix;
use exact_units::units::{Degree, Minute};
use exact_units::Unit;

let f = Format::new().digits(Digits::significant(3)).minus(Minus::Sign);
assert_eq!(f.value(0.561, &NoUnit).to_string(), "0.561");
assert_eq!(f.value(-4.0123e-7, &NoUnit).to_string(), "−401e−9");
assert_eq!(f.value(1_234_567.0, &NoUnit).to_string(), "1.23e6");
assert_eq!(f.value(1e-6, &Degree::EXPR).to_string(), "1.00e−6 °");
assert_eq!(f.value(0.0125, &Degree::EXPR).to_string(), "0.0125 °");
assert_eq!(f.value(2.5e7, &Minute::EXPR).to_string(), "25.0e6 min");
assert_eq!(f.exponent_for(2.5e7, &Minute::EXPR), 6);
// a prefix set by hand: the number as it is
assert_eq!(f.prefix(Prefix::Unit).value(2.5e7, &Minute::EXPR).to_string(), "25000000 min");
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

A range that needs a power of ten after its digits fixes it from the same end, so every value of a lane has the same: a lane of noise from $-10^{-7}$ to $10^{-7}$ degrees writes `−24e−9 °` and `100e−9 °`, and a zero as `0 °`.

### A number alone

`Format::number` writes the number as `Format::value` does, in the same prefix, digits, width and power of ten, without the unit: the tick labels of an axis whose title carries the unit, or a column under a head that does (`Format::unit`).

```rust
use exact_units::format::{Digits, Format};
use exact_units::units::Area;
use exact_units::Unit;

let column = Format::new().digits(Digits::significant(3)).over(&Area::EXPR, 0.0, 5e-4);
assert_eq!(column.unit(&Area::EXPR).to_string(), "mm²");
assert_eq!(column.number(4e-4, &Area::EXPR).to_string(), "400");
assert_eq!(column.number(7.4e-5, &Area::EXPR).to_string(), "74");
```

### Decimals from a step

The ends of a narrow range far from zero give few decimals: from 1000.1 to 1000.3 with 3 significant digits, every value reads `1000`. `Format::over_step` takes a step as well, the distance between values that must read apart, and gives at least the decimals that write the step to the same number of significant digits. With the span `hi − lo` as the step, the values of the range read apart (`1000.234`); with the step between an axis's ticks and one digit, each tick reads apart from its neighbours. For a range through zero, the span adds nothing to what its ends give. `Decimals` and `All` stay as they are.

```rust
use exact_units::format::{Digits, Format, NoUnit};

let three = Format::new().digits(Digits::significant(3));
let span = three.over_step(&NoUnit, 1000.1, 1000.3, 0.2);
assert_eq!(span.value(1000.2344, &NoUnit).to_string(), "1000.234");
let ticks = Format::new().digits(Digits::significant(1)).over_step(&NoUnit, 0.0, 1.0, 0.25);
assert_eq!(ticks.number(0.25, &NoUnit).to_string(), "0.2");
assert_eq!(ticks.number(0.75, &NoUnit).to_string(), "0.8");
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

## A number that changes in place

A readout under a cursor, a lane's scale or a live table changes many times a second, and a number that gets one character longer pushes everything beside it. A `Field` writes such a number so that nothing moves. It takes a value and a unit as `Format` does, and it differs in what it holds:

- `Field` is the settings: how many decimals, which prefix, where the sign goes. It is `Copy` and can be a `const`, and one serves every place that writes alike.
- `Held` is the state of one place, 18 bytes: the prefix, the decimals and the width written so far. Each readout, lane or column has its own, and it belongs to one unit.

`Field::range` sets the prefix, the decimals and the width from the ends of a range, and `Field::show` writes a value:

```rust
use exact_units::format::{Decimals, FIGURE_SPACE, Field, Held};
use exact_units::units::Ampere;
use exact_units::Unit;

const LANE: Field = Field::live(Decimals::significant(4));
let mut held = Held::new();
LANE.range(&mut held, -2.0, 2.0, &Ampere::EXPR);
let mut text = |x: f64| LANE.show(&mut held, Some(x), &Ampere::EXPR).to_string();
let s = FIGURE_SPACE;
assert_eq!(text(0.012), format!("{s}0.012 A"));
assert_eq!(text(-0.012), "−0.012 A");
assert_eq!(text(-0.0002), format!("{s}0.000 A"));
```

The minus is U+2212 and has a place of its own, thousands stand apart by a thin space (U+2009), and a value that rounds to zero has no sign. `SignPlace::WhenNegative` keeps no place until a number is negative, for a duration or a size, and `SignPlace::Plus` writes the `+` as well.

A value past the range keeps the prefix and widens the number, and the number stays that wide until `Field::range` is called again. `Field::grow` is for a range that follows live data: it only widens.

### A prefix with a margin

A field without a range follows its value. A value that wanders around 1000 µs would flip between µs and ms, so the prefix changes with a margin: up from 1200, down under 0.8 of the larger unit. The margin is compared on the decimal digits, so 0.0012 s is exactly 1200 µs. A range set anew keeps its prefix by the same margin. `Field::prefix` fixes one instead.

```rust
use exact_units::format::{Decimals, Field, Held, SignPlace};
use exact_units::units::Second;
use exact_units::Unit;

// known to 1 µs, with room for "1 200" from the start
const DURATION: Field = Field::live(Decimals::DownTo { step: -6, most: 3 })
    .sign(SignPlace::WhenNegative)
    .room(5);
let mut held = Held::new();
let mut text = |x: f64| DURATION.show(&mut held, Some(x), &Second::EXPR).to_string();
assert_eq!(text(998e-6), "\u{2007}\u{2009}998 µs");
assert_eq!(text(1.001e-3), "1\u{2009}001 µs");
assert_eq!(text(1.2e-3), "1.200 ms");
assert_eq!(text(0.8e-3), "0.800 ms");
assert_eq!(text(0.799e-3), "\u{2007}\u{2009}799 µs");
```

`Decimals` says how many digits follow the point: a number of `Places`, `DownTo` a step that the source can tell apart (none in µs and three in ms, above), or a number of `Significant` digits at the larger end of the range.

### No value

No value (`None`) and NaN write a dash at the place of the last digit, in the width of the number, and the unit stays. An infinity writes `∞` in the same place, since −∞ dB is a level and not a missing one.

### A value that stays

`Field::still` is for a card or a table's cell. A still value has the decimals it has and no more than `Decimals` allows, with a `~` before a value that needed rounding. Without a range it takes the prefix that `Format` chooses. Rows written with one `Held` align on the decimal mark once `Field::measure` has seen all of them:

```rust
use exact_units::format::{Decimals, Field, Held};
use exact_units::units::Volt;
use exact_units::{Prefix, Unit};

let cell = Field::still(Decimals::Places(3)).prefix(Prefix::Unit);
let rows = [12.5, 3.0, 0.12345];
let mut column = Held::new();
for x in rows {
    cell.measure(&mut column, Some(x), &Volt::EXPR);
}
let texts = rows.map(|x| cell.show(&mut column, Some(x), &Volt::EXPR).number().to_string());
assert_eq!(texts[0], "\u{2007}12.5\u{2007}\u{2007}");
assert_eq!(texts[1], "\u{2007}\u{2007}3\u{2008}\u{2007}\u{2007}\u{2007}");
assert_eq!(texts[2], "\u{2007}~0.123");
```

The text of a `Field` is for a person. A reader of this crate takes the text of a `Format`, which has no spaces between thousands.
