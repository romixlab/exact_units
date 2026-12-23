---
level: basic
---

# Printing values

A `Fixed` prints in two ways.

## `{}`: the stored number with its scale

`{}` shows exactly what is stored: the number and the scale's symbol. Nothing is converted, so nothing is rounded.

```rust
use exact_units::{Fixed, Kibibytes, Micros, Q15, fixed, prefix::Milli, units::{Ratio, Volt}};

let t: Micros<u32> = Fixed::new(1500);
let v: Fixed<Volt, Milli, i16> = Fixed::new(1250);
let k: Kibibytes<u16> = Fixed::new(4);
let q: Q15<Ratio> = fixed!(0.5);

assert_eq!(t.to_string(), "1500 µs");
assert_eq!(v.to_string(), "1250 mV");
assert_eq!(k.to_string(), "4 KiB");
assert_eq!(q.to_string(), "16384·2⁻¹⁵"); // a scale without a name shows as a power
```

## `{:#}`: the value in the unit itself

`{:#}` shows the value in the unit, without a prefix. It is exact too: a binary fraction prints all its digits.

```rust
use exact_units::{Fixed, Kibibytes, Micros, Q15, fixed, prefix::Milli, units::{Ratio, Volt}};

let t: Micros<u32> = Fixed::new(1500);
let v: Fixed<Volt, Milli, i16> = Fixed::new(1250);
let k: Kibibytes<u16> = Fixed::new(4);
let q: Q15<Ratio> = fixed!(0.8, NearestEven);

assert_eq!(format!("{t:#}"), "0.0015 s");
assert_eq!(format!("{v:#}"), "1.25 V");
assert_eq!(format!("{k:#}"), "4096 B");
assert_eq!(format!("{q:#}"), "0.79998779296875"); // 0.8 isn't a binary fraction
```

Where the decimal doesn't end, or the scale has a $\pi$ in it, no digits are the value. The digits of a float near it then follow a `≈`:

```rust
use exact_units::{Fixed, prefix::Rational, units::Volt};

let third = Fixed::<Volt, Rational<1, 3>, u8>::new(1);
assert_eq!(format!("{third:#}"), "≈0.3333333333333333 V");
assert_eq!(format!("{third:#.2}"), "0.33 V"); // the precision names the rounding
```

## Prefixes on powers

The SI Brochure (9th ed., §3) gives a prefix to its symbol, and the power applies to the prefixed unit: [[mm³]] is $(10^{-3}\,\unit{m})^3$, so $10^{-9}\,\unit{m^3}$. A scale of $10^{-3}$ on [[m³/s]] is therefore not `mm³/s`, it is `dm³/s`.

`{}` writes a scale the way people write it, where that is exact. A power of ten moves inside when the exponent is a multiple of the power and the prefix is one used with it: d, c, m, µ and n on [[m²]] and [[m³]], k on [[m²]] (`km²`), c, m, µ, n and k on [[m⁻¹]] (`cm⁻¹`). On a power of another unit the prefixes by thousands that unit takes move inside: $10^{-6}\,\unit{V^2}$ is `mV²`. A volume stays in cubic metres: $10^{-6}\,\unit{m^3}$ is `cm³`, never `mL`. A value in litres is in the unit `Litre`, which writes `mL`.

```rust
use exact_units::{Fixed, prefix::{Mega, Micro, Milli, Nano, Pow10}, units::{Area, Litre, Per, Second, Volume, VolumetricFlow}};

assert_eq!(Fixed::<Area, Micro, u8>::new(5).to_string(), "5 mm²");
assert_eq!(Fixed::<Area, Pow10<-4>, u8>::new(5).to_string(), "5 cm²");
assert_eq!(Fixed::<Area, Mega, u8>::new(5).to_string(), "5 km²");
assert_eq!(Fixed::<Volume, Micro, u8>::new(5).to_string(), "5 cm³");
assert_eq!(Fixed::<VolumetricFlow, Milli, u8>::new(5).to_string(), "5 dm³/s");
assert_eq!(Fixed::<Per<Volume, Second>, Nano, u8>::new(5).to_string(), "5 mm³/s");
assert_eq!(Fixed::<Litre, Milli, u8>::new(5).to_string(), "5 mL");
```

Anything else keeps the prefix on the whole unit, in parentheses: $10^{-3}$ on [[m²]] has no prefix that is its square root, and nobody reads `dam³` or `hm²`. A scale with no prefix of its own stays after the number. These are unchanged for a unit that takes no prefix, such as `ft³`.

```rust
use exact_units::{Fixed, prefix::{Hecto, Kilo, Milli, Pow10}, units::{Area, Volume}};

assert_eq!(Fixed::<Area, Milli, u8>::new(5).to_string(), "5 m(m²)");
assert_eq!(Fixed::<Area, Hecto, u8>::new(5).to_string(), "5 h(m²)");
assert_eq!(Fixed::<Volume, Kilo, u8>::new(5).to_string(), "5 k(m³)");
assert_eq!(Fixed::<Area, Pow10<4>, u8>::new(5).to_string(), "5·10⁴ m²");
```

A product takes its prefix on its first factor where that factor takes one: `mN·m`, `µV·A`. A product whose first factor takes none keeps the prefix on the whole of it, `m(kg·m²)`.

### On a quotient

A scale on a quotient has two sides to go to. The default is the numerator, the SI practice: `mV/m`, `MV/s`, `nV/√Hz`, and `Per<Volt, Meter>` writes the same as the marker `ElectricFieldStrength`. Some units are written another way, and `{}` follows them in this order. The first that fits decides.

1. `dB` and `Np` take no prefix on a quotient. It goes into the denominator: k, c, m, µ and n on the metre, k, M and G on the hertz, m, µ and n on the second. Otherwise the scale stays on the whole unit, as `c(dB/m)`: 100 [[m]] has no prefix.
2. Over `m` and `m²`, the denominator is `cm` or `cm²` where that leaves a prefix in steps of $10^3$ on the numerator: `µS/cm`, `kV/cm`, `mW/cm²`.
3. $10^6$ over `m²` is `mm²`: `A/mm²`.
4. Otherwise the numerator takes the prefix, and `g` stands for `kg` from the gram down: `g/m²`, `mg/s`, the `µg/m³` of air quality.

A value keeps its unit here too: a `Density` in `Micro` is `mg/m³`, and a value in grams per litre is a `Per<Gram, Litre>`, which writes `mg/L`.

| Unit | Scale | Written | Rule |
|---|---|---|---|
| `Per<Decibel, Meter>` | $10^{-3}$ | `dB/km` | 1 |
| `Per<Decibel, Meter>` | $10^2$ | `dB/cm` | 1 |
| `Per<Decibel, Meter>` | $10^{-2}$ | `c(dB/m)` | 1 |
| `Per<Neper, Meter>` | $10^{-3}$ | `Np/km` | 1 |
| `Per<Decibel, Hertz>` | $10^{-6}$ | `dB/MHz` | 1 |
| `Conductivity` | $10^{-4}$ | `µS/cm` | 2 |
| `Conductivity` | $10^{-1}$ | `mS/cm` | 2 |
| `ElectricFieldStrength` | $10^5$ | `kV/cm` | 2 |
| `HeatFluxDensity` | $10^1$ | `mW/cm²` | 2 |
| `CurrentDensity` | $10^6$ | `A/mm²` | 3 |
| `Conductivity` | $10^{-3}$ | `mS/m` | 4 |
| `Per<Volt, Meter>` | $10^{-3}$ | `mV/m` | 4 |
| `SurfaceDensity` | $10^{-3}$ | `g/m²` | 4 |
| `Density` | $10^{-6}$ | `mg/m³` | 4 |
| `MassFlow` | $10^3$ | `k(kg/s)` | none |
| `Momentum` | $10^{-3}$ | `m(kg·m/s)` | none |

A unit with a compound numerator, a ratio on top or a numerator that isn't SI (ft, min, [[°]]) keeps its form, and so does a unit known by name only. So does a denominator of its own: `Kilometre`, `Metres100` and `Feet100` print as they are, and `{:#}` and `with_unit` write them with their datasheet's spelling, since those write a value in the bare symbol.

```rust
use exact_units::{Fixed, prefix::{Centi, Micro, Milli, Pow10}, units::{Conductivity, Decibel, Density, ElectricFieldStrength, Gram, Litre, Meter, Per, Volt, Volume}};

assert_eq!(Fixed::<Per<Decibel, Meter>, Milli, u8>::new(5).to_string(), "5 dB/km");
assert_eq!(Fixed::<Per<Decibel, Meter>, Centi, u8>::new(5).to_string(), "5 c(dB/m)");
assert_eq!(Fixed::<Density, Micro, u8>::new(5).to_string(), "5 mg/m³");
assert_eq!(Fixed::<Per<Gram, Litre>, Milli, u8>::new(5).to_string(), "5 mg/L");
assert_eq!(Fixed::<Per<Gram, Volume>, Micro, u8>::new(5).to_string(), "5 µg/m³");
assert_eq!(Fixed::<Conductivity, Pow10<-4>, u8>::new(5).to_string(), "5 µS/cm");
assert_eq!(Fixed::<ElectricFieldStrength, Pow10<5>, u8>::new(5).to_string(), "5 kV/cm");
assert_eq!(Fixed::<Per<Volt, Meter>, Milli, u8>::new(5).to_string(), "5 mV/m");
```

### The text alone

This is the text alone. The type, equality, conversion, the wire and serde's numbers don't change. `serde::with_unit` reads every spelling here, and the older ones too: `m(dB/m)`, `·10⁻⁴ S/m`, `dS/m`, `µ(V·A)`, and litres on the markers `Volume`, `VolumetricFlow`, `Density` and `MolarConcentration` (`5 mL`, `5 L/s`, `5 mg/L`). A quotient reads in any spelling people use, whichever one the field writes, so a `Density` takes `5 mg/L`, `5 g/m³` and `5 mg/mL`, and a `Conductivity` takes `5 uS/cm`.

## `{:e}`: scientific notation

`{:e}` and `{:E}` write the stored number in scientific notation, then the prefix and the unit as `{}` does. A float far from 1 then reads at a glance instead of as thirty zeros. `{:#e}` writes the value in the unit itself: where the scale is a power of ten, that power moves into the exponent and the digits stay the same, so nothing is rounded.

```rust
use exact_units::{Fixed, prefix::Kilo, units::Gram};

let m = Fixed::<Gram, Kilo, f64>::try_new(8.6828e-30).unwrap();
assert_eq!(format!("{m:e}"), "8.6828e-30 kg");
assert_eq!(format!("{m:#e}"), "8.6828e-27 g");
assert_eq!(format!("{m:.3e}"), "8.683e-30 kg");
```

It is there for the primitive storages, which have their own `LowerExp`. A precision passes to that, as for `{}`.

## Precision, width, sign

`{:#}` takes the usual format options. Precision rounds the printed digits, half to even:

```rust
use exact_units::{Fixed, Q15, fixed, prefix::Milli, units::{Ratio, Volt}};

let v: Fixed<Volt, Milli, i16> = Fixed::new(1250);
let q: Q15<Ratio> = fixed!(0.8, NearestEven);

assert_eq!(format!("{v:#.1}"), "1.2 V");
assert_eq!(format!("{v:+#.2}"), "+1.25 V");
assert_eq!(format!("{v:>#10.2}"), "    1.25 V");
assert_eq!(format!("{q:#.3}"), "0.800");
```

## Debug

`{:?}` names the unit and the storage, and the bounds when there are some:

```rust
use exact_units::{Fixed, Range, prefix::Milli, units::{Second, Volt}};

type Timeout = Fixed<Second, Milli, u16, Range<1, 5000>>;

assert_eq!(format!("{:?}", Fixed::<Volt, Milli, i16>::new(1250)), "Volt(1250 mV i16)");
assert_eq!(format!("{:?}", Timeout::bounded(100)), "Second(100 ms u16, 1..=5000)");
```

## On a microcontroller

With the `defmt` feature every type implements `defmt::Format`, so a firmware logs `1500 µs` without `core::fmt`.
