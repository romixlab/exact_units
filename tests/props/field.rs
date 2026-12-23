//! A live `Field` keeps every text of one place at one width until a longer number widens it, for any
//! numbers in any order, and its digits are the number rounded. Strings, so no Kani proof.

use exact_units::format::{Decimals, Field, Held, SignPlace, THIN_SPACE};
use exact_units::units::Volt;
use exact_units::{Prefix, Unit};

/// Any numbers one after another: the number is as wide as `held` says, which never shrinks, a longer one only widens
/// it, and no zero has a sign.
fn steady(field: Field, range: Option<(f64, f64)>, xs: &[Option<f64>]) {
    let mut held = Held::new();
    if let Some((lo, hi)) = range {
        field.range(&mut held, lo, hi, &Volt::EXPR);
    }
    let mut before = held;
    for &x in xs {
        let text = field.show(&mut held, x, &Volt::EXPR);
        let (number, unit) = (text.number().to_string(), text.unit().to_string());
        let cells = usize::from(held.number_cells());
        assert_eq!(number.chars().count(), cells, "{number:?} of {x:?}");
        assert!(held.number_cells() >= before.number_cells(), "{x:?}");
        assert!(held.unit_cells() >= before.unit_cells(), "{x:?}");
        assert!(unit.chars().count() <= usize::from(held.unit_cells()));
        let digits: Vec<char> = number.chars().filter(char::is_ascii_digit).collect();
        if digits.iter().all(|&c| c == '0') && text.number().is_number() {
            assert!(!number.contains(['−', '+']), "{number:?} of {x:?}");
        }
        // the same number again changes nothing
        let again = field.show(&mut held.clone(), x, &Volt::EXPR);
        assert_eq!(again.to_string(), text.to_string());
        before = held;
    }
}

/// The rows of a column measured first are all written at one width.
fn measured(field: Field, xs: &[Option<f64>]) {
    let mut held = Held::new();
    for &x in xs {
        field.measure(&mut held, x, &Volt::EXPR);
    }
    let cells = held.number_cells();
    for &x in xs {
        let text = field.show(&mut held, x, &Volt::EXPR).number().to_string();
        assert_eq!(
            text.chars().count(),
            usize::from(cells),
            "{text:?} of {x:?}"
        );
    }
}

/// In one prefix, the digits are those Rust's float formatting writes, which rounds the float's exact value to even.
/// For a float of up to 48 digits: the ones after that are written as zeros.
fn rounded(x: f64, decimals: u8) {
    let field = Field::live(Decimals::Places(decimals)).prefix(Prefix::Unit);
    let text = field.show(&mut Held::new(), Some(x), &Volt::EXPR);
    let ours = text.number().to_string().replace(THIN_SPACE, "");
    let ours = ours.trim().replace('−', "-");
    let mut std = format!("{x:.*}", usize::from(decimals));
    if std.starts_with('-') && !std.contains(|c: char| ('1'..='9').contains(&c)) {
        std.remove(0);
    }
    assert_eq!(ours, std, "{x:e}");
}

/// A still number whose digits fit has those `{}` writes of the same float.
fn shortest(x: f32) {
    let field = Field::still(Decimals::Places(30)).prefix(Prefix::Unit);
    let text = field.show(&mut Held::new(), Some(x), &Volt::EXPR);
    let ours = text.number().to_string().replace(THIN_SPACE, "");
    assert_eq!(ours.replace('−', "-"), format!("{x}"), "{x:e}");
}

#[cfg(not(any(kani, fuzzing)))]
mod proptests {
    use super::*;
    use proptest::prelude::*;

    /// Where the prefix changes.
    const UNITS: &[f64] = &[1e-12, 1e-9, 1e-6, 1e-3, 1.0, 1e3, 1e6, 1e9];

    /// Any float, those around a change of prefix, and no value.
    fn number() -> impl Strategy<Value = Option<f64>> {
        prop_oneof![
            2 => any::<f64>().prop_map(Some),
            6 => (0.7..1.3f64, proptest::sample::select(UNITS), any::<bool>()).prop_map(|(m, e, neg)| {
                let x = m * e;
                Some(if neg { -x } else { x })
            }),
            1 => Just(Some(-0.0)),
            1 => Just(None),
        ]
    }

    fn field() -> impl Strategy<Value = Field> {
        let decimals = prop_oneof![
            (0..5u8).prop_map(Decimals::Places),
            (-9..3i8, 0..5u8).prop_map(|(step, most)| Decimals::DownTo { step, most }),
            (1..6u8).prop_map(Decimals::significant),
        ];
        let sign = prop_oneof![
            Just(SignPlace::Kept),
            Just(SignPlace::WhenNegative),
            Just(SignPlace::Plus),
        ];
        (decimals, sign, 0..9u8, any::<bool>()).prop_map(|(d, sign, room, still)| {
            let field = if still {
                Field::still(d)
            } else {
                Field::live(d)
            };
            field.sign(sign).room(room)
        })
    }

    proptest! {
        #[test]
        fn any_numbers_stay_in_place(
            field in field(),
            range in proptest::option::of((-1e4..1e4f64, -1e4..1e4f64)),
            xs in proptest::collection::vec(number(), 1..12),
        ) {
            steady(field, range, &xs);
        }

        #[test]
        fn a_measured_column_has_one_width(
            field in field(),
            xs in proptest::collection::vec(number(), 1..12),
        ) {
            measured(field.prefix(Prefix::Unit), &xs);
        }

        #[test]
        fn an_f32_has_its_own_digits(x in prop_oneof![-1e6..1e6f32, -1.0..1.0f32]) {
            if x != 0.0 && x.abs() > 1e-18 {
                shortest(x);
            }
        }

        #[test]
        fn the_digits_are_the_number_rounded(x in number(), decimals in 0..20u8) {
            if let Some(x) = x.filter(|x| x.abs() < 1e28) {
                rounded(x, decimals);
            }
        }
    }
}
