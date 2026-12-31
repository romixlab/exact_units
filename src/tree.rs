//! One walk over a unit tree: symbol, type name, dimension, factor, comparison and the unit after a number are
//! written once, for [UnitExpr], [SIExpr](crate::SIExpr) and its owned form, and for a client's own
//! unit model (`wire_weaver_client`'s `DynUnit`): a unit known at run time or only from introspection data is shown
//! exactly like the same unit known from a type.
//!
//! A unit model implements [Tree], and [BaseSource] through [tree::exp_of](exp_of) and [tree::each_base](each_base)
//! for its dimension's distinguished bases; the functions here do the rest:
//!
//! ```
//! use exact_units::tree::{self, Node, Tree};
//! use exact_units::{BaseSource, MarkerId};
//!
//! /// A unit as some client keeps it: names it only knows, and quotients of them.
//! enum MyUnit {
//!     Name(&'static str),
//!     Per(Box<MyUnit>, Box<MyUnit>),
//! }
//!
//! impl<'a> Tree<'a> for &'a MyUnit {
//!     fn node(&self) -> Option<Node<'a, Self>> {
//!         Some(match *self {
//!             MyUnit::Name(n) => Node::Named { crate_name: None, name: n, symbol: n, names: None, dim: None, scale: None },
//!             MyUnit::Per(a, b) => Node::Div(&**a, &**b),
//!         })
//!     }
//! }
//!
//! impl BaseSource for &MyUnit {
//!     fn exp_of(&self, base: MarkerId<'_>) -> Option<i32> {
//!         tree::exp_of(self, base)
//!     }
//!
//!     fn each_base<'s>(&'s self, f: &mut dyn FnMut(MarkerId<'s>)) -> bool {
//!         tree::each_base(self, &mut |b| f(b))
//!     }
//! }
//!
//! let u = MyUnit::Per(Box::new(MyUnit::Name("rpm")), Box::new(MyUnit::Name("s")));
//! assert_eq!(tree::symbol(&&u).to_string(), "rpm/s");
//! assert_eq!(tree::name(&&u).to_string(), "Per<rpm, s>");
//! assert_eq!(tree::dim(&&u), None);
//! ```

use crate::unit::write_superscript;
use crate::{BaseSource, Dim, Exp, MAX_TRUE_BASES};
use crate::{Magnitude, MarkerId, UnitNames, UnitTable};
use crate::{Prefix, PrefixPolicy, UnitExpr};
use core::fmt;

/// Deepest nesting of a unit tree that is followed. A run-time unit comes from another device, so its depth is
/// bounded here and not by the stack: a deeper part is shown as `…` and has no dimension or factor.
///
/// A typed unit is never deeper: [Per](crate::units::Per), [Times](crate::units::Times) and
/// [Sqrt](crate::units::Sqrt) count their levels ([Unit::DEPTH](crate::Unit::DEPTH)), and one of more than 32 is a
/// compile error where its tree is used:
///
/// ```compile_fail
/// # #[cfg(feature = "quantities")] {
/// use exact_units::Unit;
/// use exact_units::units::{Meter, Per, Times};
///
/// // two levels per step over Meter's one, the dimension stays m
/// type L3 = Times<Per<Meter, Meter>, Meter>;
/// type L9 = Times<Per<Times<Per<Times<Per<L3, Meter>, Meter>, Meter>, Meter>, Meter>, Meter>;
/// type L15 = Times<Per<Times<Per<Times<Per<L9, Meter>, Meter>, Meter>, Meter>, Meter>, Meter>;
/// type L21 = Times<Per<Times<Per<Times<Per<L15, Meter>, Meter>, Meter>, Meter>, Meter>, Meter>;
/// type L27 = Times<Per<Times<Per<Times<Per<L21, Meter>, Meter>, Meter>, Meter>, Meter>, Meter>;
/// type L33 = Times<Per<Times<Per<Times<Per<L27, Meter>, Meter>, Meter>, Meter>, Meter>, Meter>;
/// let _ = <L33 as Unit>::EXPR;
/// # }
/// # #[cfg(not(feature = "quantities"))]
/// # compile_error!("the example needs Meter");
/// ```
pub const MAX_UNIT_DEPTH: usize = 32;

/// One node of a unit tree, its children as `E`.
// A node lives for one step of a walk on the stack; boxing the named variant would need alloc
#[expect(
    clippy::large_enum_variant,
    reason = "one node on the stack per step, boxing needs alloc"
)]
#[derive(Debug)]
pub enum Node<'a, E> {
    /// A named unit. `dim` and `scale` are `None` for a unit known by its name only (a user's marker that a client
    /// sees in introspection data, an [SIExpr](crate::SIExpr)'s `Ref` leaf): it is shown by name, without a dimension
    /// or a conversion to SI. With its crate it is a reference by [MarkerId], which [Resolved] looks up in a table.
    Named {
        /// The crate that declares the marker ([MarkerId]), `None` for a unit a client knows by
        /// name only.
        crate_name: Option<&'a str>,
        /// The marker's name: `Volt`.
        name: &'a str,
        /// As written after a number: `V`; a unit known by name only has its name here.
        symbol: &'a str,
        /// How it is written in other notations and read from text, `None` for a unit known by name only, or by its
        /// symbol only (a client's own unit model): [Notation::Ascii](crate::Notation::Ascii) transliterates the
        /// symbol, [Notation::Ucum](crate::Notation::Ucum) has no code for it.
        names: Option<UnitNames<'a>>,
        /// The unit's dimension, `None` for a unit known by name only.
        dim: Option<Dim<'a>>,
        /// The exact factor to coherent SI, `None` for a unit known by name only.
        scale: Option<Magnitude>,
    },
    /// `A · B`
    Mul(E, E),
    /// `A / B`
    Div(E, E),
    /// `A` to an integer power
    Pow(E, i8),
    /// `√A`, a dimension with half exponents (`V/√Hz`)
    Sqrt(E),
}

impl<'a, E> Node<'a, E> {
    /// The same node with its children turned into another tree's (a named node has none).
    pub fn map<F>(self, mut f: impl FnMut(E) -> F) -> Node<'a, F> {
        match self {
            Node::Named {
                crate_name,
                name,
                symbol,
                names,
                dim,
                scale,
            } => Node::Named {
                crate_name,
                name,
                symbol,
                names,
                dim,
                scale,
            },
            Node::Mul(a, b) => Node::Mul(f(a), f(b)),
            Node::Div(a, b) => Node::Div(f(a), f(b)),
            Node::Pow(a, n) => Node::Pow(f(a), n),
            Node::Sqrt(a) => Node::Sqrt(f(a)),
        }
    }
}

/// A unit tree: [UnitExpr] (`&'static` children), [SIExpr](crate::SIExpr) (children decoded on the
/// way), or a client's own model. Children are `Self`, usually a reference into the tree.
pub trait Tree<'a>: Sized {
    /// The node, `None` when it can't be read (children that don't decode). Its names live for `'a`, so a
    /// [dim] of the tree can name distinguished bases after the walk.
    fn node(&self) -> Option<Node<'a, Self>>;
}

/// The symbol as written after a number: `V`, `N·m/(rad/s)`, `(rad/s)·(rad/s)`, `m²`.
pub fn symbol<'t, E: Tree<'t>>(e: &E) -> impl fmt::Display + '_ {
    Show(e, |e, f, depth| write_symbol(*e, f, depth))
}

/// The type name: `Volt`, `Per<Torque, AngularVelocity>`, `Pow<Meter, 2>`.
pub fn name<'t, E: Tree<'t>>(e: &E) -> impl fmt::Display + '_ {
    Show(e, |e, f, depth| write_name(*e, f, depth))
}

/// [name] of a tree that is a reference itself (`&UnitExpr`), for an `impl Display` that outlives the call.
pub(crate) fn name_of<'t, E: Tree<'t>>(e: E) -> impl fmt::Display {
    Show(e, write_name)
}

/// [symbol] of a tree held by value, for an `impl Display` that outlives the call.
#[cfg(feature = "shrink_wrap")]
pub(crate) fn symbol_of<'t, E: Tree<'t>>(e: E) -> impl fmt::Display {
    Show(e, |e, f, depth| write_symbol(e, f, depth))
}

/// The dimension of the whole tree, its distinguished bases read from the tree on demand (so it borrows the tree);
/// `None` when an exponent leaves ±63½ or a root isn't whole halves, a part is known by name only or doesn't decode,
/// or the tree is deeper than [MAX_UNIT_DEPTH]. [exp_of] and [each_base] implement [BaseSource] for a tree of one's
/// own.
pub fn dim<'e, 't: 'e, E: Tree<'t> + BaseSource + Sync>(e: &'e E) -> Option<Dim<'e>> {
    let system = system_at(e, 0)?.unwrap_or_else(|| Dim::ONE.counted_system());
    Dim::of_source(system, exps_at(e, 0)?, e)
}

/// The system of the tree's true exponents: `Some(None)` where it has none (a ratio, an angle), `None` where two
/// parts count in two systems or a part can't be read.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "depth < MAX_UNIT_DEPTH, checked first"
)]
#[expect(
    clippy::option_option,
    reason = "the outer None: two systems or a part unread; the inner None: no true exponent, any system"
)]
fn system_at<'t, E: Tree<'t>>(e: &E, depth: usize) -> Option<Option<(crate::SystemRef<'t>, u8)>> {
    if depth >= MAX_UNIT_DEPTH {
        return None;
    }
    let d = depth + 1;
    let part = |x: &E| -> Option<Option<(crate::SystemRef<'t>, u8)>> {
        if exps_at(x, d)?.iter().all(|e| *e == 0) {
            Some(None)
        } else {
            system_at(x, d)
        }
    };
    match e.node()? {
        Node::Named { dim, .. } => {
            let dim = dim?;
            Some(dim.has_true_exps().then(|| dim.counted_system()))
        }
        Node::Mul(a, b) | Node::Div(a, b) => match (part(&a)?, part(&b)?) {
            (None, x) | (x, None) => Some(x),
            (Some(x), Some(y)) => x.0.same(&y.0).then_some(Some(x)),
        },
        Node::Pow(a, _) | Node::Sqrt(a) => system_at(&a, d),
    }
}

/// The exponent in halves of the distinguished base `base` in the tree, `None` like [dim]: what
/// [BaseSource::exp_of] answers for a tree.
pub fn exp_of<'t, E: Tree<'t>>(e: &E, base: MarkerId<'_>) -> Option<i32> {
    exp_of_at(e, base, 0)
}

/// Calls `f` with every distinguished base of the tree's named units, `false` where a part is known by name only or
/// doesn't decode: what [BaseSource::each_base] does for a tree.
pub fn each_base<'t, E: Tree<'t>>(e: &E, f: &mut dyn FnMut(MarkerId<'t>)) -> bool {
    each_base_at(e, f, 0)
}

/// Factor to coherent SI of the whole tree, rounded to a float (once for each unit in it and once for each product or
/// quotient); `None` like [dim], and where a scale keeps a measured constant
/// (μ₀, G), which has no value without a named set ([Magnitude::resolve](crate::Magnitude::resolve)).
pub fn factor<'t, E: Tree<'t>>(e: &E) -> Option<f64> {
    factor_at(e, 0)
}

/// The same tree: crates, names, symbols, dimensions and scales of every named unit, and the same shape.
pub fn same<'s, 't, A: Tree<'s>, B: Tree<'t>>(a: &A, b: &B) -> bool {
    same_at(a, b, 0)
}

impl Tree<'static> for &UnitExpr {
    fn node(&self) -> Option<Node<'static, Self>> {
        Some(match **self {
            UnitExpr::Named(def) => Node::Named {
                crate_name: Some(def.id.crate_name),
                name: def.id.name,
                symbol: def.names.symbol,
                names: Some(def.names),
                dim: Some(def.dim),
                scale: Some(def.scale),
            },
            UnitExpr::Mul(a, b) => Node::Mul(a, b),
            UnitExpr::Div(a, b) => Node::Div(a, b),
            UnitExpr::Pow(a, n) => Node::Pow(a, n),
            UnitExpr::Sqrt(a) => Node::Sqrt(a),
        })
    }
}

/// A tree whose leaves known by name only are looked up in a table: a leaf with its crate and no dimension (an
/// [SIExpr](crate::SIExpr)'s `Ref`) that the table lists walks as the table's definition, one it doesn't list stays
/// known by name only. Every walk here reads it like any other tree.
///
/// ```
/// # #[cfg(all(feature = "shrink_wrap", feature = "electrical"))] {
/// use exact_units::tree::{self, Resolved};
/// use exact_units::units::{self, Volt};
/// use exact_units::{SIExpr, Unit};
///
/// let id = Volt::EXPR.def().unwrap().id;
/// let r = SIExpr::Ref(id);
/// assert_eq!(tree::dim(&r), None);
/// assert_eq!(tree::symbol(&r).to_string(), "Volt");
/// assert_eq!(tree::dim(&Resolved::new(r.clone(), &units::TABLE)), Some(Volt::DIM));
/// assert_eq!(tree::symbol(&Resolved::new(r, &units::TABLE)).to_string(), "V");
/// # }
/// ```
#[derive(Debug)]
pub struct Resolved<'a, E, T: ?Sized> {
    tree: E,
    table: &'a T,
}

impl<'a, E, T: ?Sized> Resolved<'a, E, T> {
    /// `tree` with its references looked up in `table`.
    pub const fn new(tree: E, table: &'a T) -> Self {
        Resolved { tree, table }
    }
}

impl<E: Clone, T: ?Sized> Clone for Resolved<'_, E, T> {
    fn clone(&self) -> Self {
        Resolved {
            tree: self.tree.clone(),
            table: self.table,
        }
    }
}

impl<'a, E: Tree<'a>, T: UnitTable + ?Sized> Tree<'a> for Resolved<'a, E, T> {
    fn node(&self) -> Option<Node<'a, Self>> {
        let table = self.table;
        let node = self.tree.node()?;
        if let Node::Named {
            crate_name: Some(crate_name),
            name,
            dim: None,
            ..
        } = node
            && let Some(def) = table.unit(MarkerId { crate_name, name })
        {
            return Some(Node::Named {
                crate_name: Some(def.id.crate_name),
                name: def.id.name,
                symbol: def.names.symbol,
                names: Some(def.names),
                dim: Some(def.dim),
                scale: Some(def.scale),
            });
        }
        Some(node.map(|tree| Resolved { tree, table }))
    }
}

/// Needs parentheses when it stands next to `·` or `/`.
fn is_compound<E>(node: &Node<'_, E>) -> bool {
    match node {
        Node::Named { symbol, .. } => symbol.contains(['/', '·']),
        // `m²`, `(m/s)²`, `√Hz`: the power and the root bind tighter than `·` and `/`
        Node::Pow(..) | Node::Sqrt(..) => false,
        _ => true,
    }
}

/// The symbol: `V`, `N·m/(rad/s)`, `(rad/s)·(rad/s)`, `m²`.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "depth < MAX_UNIT_DEPTH, checked first"
)]
fn write_symbol<'t, E: Tree<'t>>(e: &E, f: &mut fmt::Formatter<'_>, depth: usize) -> fmt::Result {
    if depth >= MAX_UNIT_DEPTH {
        return f.write_str("…");
    }
    let Some(node) = e.node() else {
        return f.write_str("?");
    };
    let side = |f: &mut fmt::Formatter<'_>, e: &E, parens: &dyn Fn(&Node<'_, E>) -> bool| {
        let parens = e.node().is_some_and(|n| parens(&n));
        if parens {
            f.write_str("(")?;
        }
        write_symbol(e, f, depth + 1)?;
        if parens {
            f.write_str(")")?;
        }
        Ok(())
    };
    match &node {
        Node::Named { symbol, .. } => f.write_str(symbol),
        Node::Mul(a, b) => {
            let parens = |n: &Node<'_, E>| is_compound(n) && !matches!(n, Node::Mul(..));
            side(f, a, &parens)?;
            f.write_str("·")?;
            side(f, b, &parens)
        }
        Node::Div(a, b) => {
            side(f, a, &|n| matches!(n, Node::Div(..)))?;
            f.write_str("/")?;
            side(f, b, &is_compound)
        }
        Node::Pow(a, n) => {
            side(f, a, &|n| is_compound(n) || matches!(n, Node::Pow(..)))?;
            write_superscript(f, i32::from(*n))
        }
        Node::Sqrt(a) => {
            f.write_str("√")?;
            side(f, a, &|n| {
                is_compound(n) || matches!(n, Node::Pow(..) | Node::Sqrt(..))
            })
        }
    }
}

/// The type name: `Volt`, `Per<Torque, AngularVelocity>`, `Pow<Meter, 2>`.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "depth < MAX_UNIT_DEPTH, checked first"
)]
fn write_name<'t, E: Tree<'t>>(e: &E, f: &mut fmt::Formatter<'_>, depth: usize) -> fmt::Result {
    if depth >= MAX_UNIT_DEPTH {
        return f.write_str("…");
    }
    let Some(node) = e.node() else {
        return f.write_str("?");
    };
    let pair = |f: &mut fmt::Formatter<'_>, ty: &str, a: &E, b: &E| {
        write!(f, "{ty}<")?;
        write_name(a, f, depth + 1)?;
        f.write_str(", ")?;
        write_name(b, f, depth + 1)?;
        f.write_str(">")
    };
    match &node {
        Node::Named { name, .. } => f.write_str(name),
        Node::Mul(a, b) => pair(f, "Times", a, b),
        Node::Div(a, b) => pair(f, "Per", a, b),
        Node::Pow(a, n) => {
            f.write_str("Pow<")?;
            write_name(a, f, depth + 1)?;
            write!(f, ", {n}>")
        }
        Node::Sqrt(a) => {
            f.write_str("Sqrt<")?;
            write_name(a, f, depth + 1)?;
            f.write_str(">")
        }
    }
}

/// The true exponents of the whole tree in halves, `None` when a part doesn't decode, is known by name only, a root
/// isn't whole halves or it is too deep.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "depth < MAX_UNIT_DEPTH, checked first"
)]
fn exps_at<'t, E: Tree<'t>>(e: &E, depth: usize) -> Option<[i32; MAX_TRUE_BASES]> {
    if depth >= MAX_UNIT_DEPTH {
        return None;
    }
    let d = depth + 1;
    let zip = |a: [i32; MAX_TRUE_BASES], f: &dyn Fn(i32, usize) -> Option<i32>| {
        let mut out = [0; MAX_TRUE_BASES];
        for (i, (o, x)) in out.iter_mut().zip(a).enumerate() {
            *o = f(x, i)?;
        }
        Some(out)
    };
    match e.node()? {
        Node::Named { dim, .. } => Some(dim?.wide_exps()),
        Node::Mul(a, b) => {
            let y = exps_at(&b, d)?;
            zip(exps_at(&a, d)?, &|x, i| x.checked_add(*y.get(i)?))
        }
        Node::Div(a, b) => {
            let y = exps_at(&b, d)?;
            zip(exps_at(&a, d)?, &|x, i| x.checked_sub(*y.get(i)?))
        }
        Node::Pow(a, n) => zip(exps_at(&a, d)?, &|x, _| x.checked_mul(i32::from(n))),
        Node::Sqrt(a) => zip(exps_at(&a, d)?, &|x, _| (x % 2 == 0).then_some(x / 2)),
    }
}

#[expect(
    clippy::arithmetic_side_effects,
    reason = "depth < MAX_UNIT_DEPTH, checked first"
)]
fn exp_of_at<'t, E: Tree<'t>>(e: &E, base: MarkerId<'_>, depth: usize) -> Option<i32> {
    if depth >= MAX_UNIT_DEPTH {
        return None;
    }
    let d = depth + 1;
    match e.node()? {
        Node::Named { dim, .. } => {
            let dim = dim?;
            let mut sum = Some(0i32);
            // a named unit's dimension adds up (every Dim does), so its own walk answers
            dim.for_each_base(|b| {
                if b.base == base {
                    sum = sum.and_then(|s| s.checked_add(b.exp.wide()));
                }
            });
            sum
        }
        Node::Mul(a, b) => exp_of_at(&a, base, d)?.checked_add(exp_of_at(&b, base, d)?),
        Node::Div(a, b) => exp_of_at(&a, base, d)?.checked_sub(exp_of_at(&b, base, d)?),
        Node::Pow(a, n) => exp_of_at(&a, base, d)?.checked_mul(i32::from(n)),
        Node::Sqrt(a) => {
            let x = exp_of_at(&a, base, d)?;
            (x % 2 == 0).then_some(x / 2)
        }
    }
}

#[expect(
    clippy::arithmetic_side_effects,
    reason = "depth < MAX_UNIT_DEPTH, checked first"
)]
fn each_base_at<'t, E: Tree<'t>>(e: &E, f: &mut dyn FnMut(MarkerId<'t>), depth: usize) -> bool {
    if depth >= MAX_UNIT_DEPTH {
        return false;
    }
    let d = depth + 1;
    match e.node() {
        None | Some(Node::Named { dim: None, .. }) => false,
        Some(Node::Named { dim: Some(dim), .. }) => {
            dim.for_each_base(|b| f(b.base));
            true
        }
        Some(Node::Mul(a, b) | Node::Div(a, b)) => each_base_at(&a, f, d) && each_base_at(&b, f, d),
        Some(Node::Pow(a, _) | Node::Sqrt(a)) => each_base_at(&a, f, d),
    }
}

/// A unit expression's bases, read from its named units.
impl BaseSource for &UnitExpr {
    fn exp_of(&self, base: MarkerId<'_>) -> Option<i32> {
        exp_of(self, base)
    }

    fn each_base<'s>(&'s self, f: &mut dyn FnMut(MarkerId<'s>)) -> bool {
        each_base(self, &mut |b| f(b))
    }
}

/// The bases of the tree, its references looked up in the table.
impl<'a, E: Tree<'a>, T: UnitTable + ?Sized> BaseSource for Resolved<'a, E, T> {
    fn exp_of(&self, base: MarkerId<'_>) -> Option<i32> {
        exp_of(self, base)
    }

    fn each_base<'s>(&'s self, f: &mut dyn FnMut(MarkerId<'s>)) -> bool {
        each_base(self, &mut |b| f(b))
    }
}

/// Factor to coherent SI of the whole tree, `None` when a part doesn't decode or it is too deep.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "depth < MAX_UNIT_DEPTH, checked first"
)]
fn factor_at<'t, E: Tree<'t>>(e: &E, depth: usize) -> Option<f64> {
    if depth >= MAX_UNIT_DEPTH {
        return None;
    }
    let d = depth + 1;
    match e.node()? {
        Node::Named { scale, .. } => scale?.checked_to_f64(),
        Node::Mul(a, b) => Some(factor_at(&a, d)? * factor_at(&b, d)?),
        Node::Div(a, b) => Some(factor_at(&a, d)? / factor_at(&b, d)?),
        Node::Pow(a, n) => Some(crate::num::powi_f64(factor_at(&a, d)?, n)),
        Node::Sqrt(a) => Some(crate::num::sqrt_f64(factor_at(&a, d)?)),
    }
}

/// The exact factor to coherent SI of the whole tree, as [UnitExpr::magnitude]: `None` like [dim], or for a product a
/// [Magnitude] doesn't hold.
pub fn magnitude<'t, E: Tree<'t>>(e: &E) -> Option<Magnitude> {
    magnitude_at(e, 0)
}

#[expect(
    clippy::arithmetic_side_effects,
    reason = "depth < MAX_UNIT_DEPTH, checked first"
)]
fn magnitude_at<'t, E: Tree<'t>>(e: &E, depth: usize) -> Option<Magnitude> {
    if depth >= MAX_UNIT_DEPTH {
        return None;
    }
    let d = depth + 1;
    match e.node()? {
        Node::Named { scale, .. } => scale,
        Node::Mul(a, b) => magnitude_at(&a, d)?.checked_mul(magnitude_at(&b, d)?).ok(),
        Node::Div(a, b) => magnitude_at(&a, d)?.checked_div(magnitude_at(&b, d)?).ok(),
        Node::Pow(a, n) => {
            let a = magnitude_at(&a, d)?;
            let mut r = Magnitude::ONE;
            for _ in 0..n.unsigned_abs() {
                r = r.checked_mul(a).ok()?;
            }
            if n < 0 {
                Magnitude::ONE.checked_div(r).ok()
            } else {
                Some(r)
            }
        }
        Node::Sqrt(a) => magnitude_at(&a, d)?.checked_sqrt().ok(),
    }
}

/// A named unit without a symbol ([Ratio](crate::units::Ratio)), or products, quotients and powers of such
/// (`Ratio · Ratio`, a Q15 squared): a prefix is written as %, ‰, ppm, ppb, no prefix as nothing. A unit without a
/// symbol or names ([NoUnit](crate::format::NoUnit)) is no ratio: it takes no prefix.
pub fn is_ratio<'t, E: Tree<'t>>(e: &E) -> bool {
    ratio_at(e, 0)
}

#[expect(
    clippy::arithmetic_side_effects,
    reason = "depth < MAX_UNIT_DEPTH, checked first"
)]
fn ratio_at<'t, E: Tree<'t>>(e: &E, depth: usize) -> bool {
    if depth >= MAX_UNIT_DEPTH {
        return false;
    }
    match e.node() {
        Some(Node::Named { symbol, names, .. }) => symbol.is_empty() && names.is_some(),
        Some(Node::Mul(a, b) | Node::Div(a, b)) => {
            ratio_at(&a, depth + 1) && ratio_at(&b, depth + 1)
        }
        Some(Node::Pow(a, _) | Node::Sqrt(a)) => ratio_at(&a, depth + 1),
        None => false,
    }
}

/// Whether a prefix is written straight before this unit's symbol (`mV`, `mm/s`, `mN·m`): a named unit whose symbol
/// takes one, see [prefix_binds], or a product whose first factor is one plain unit that takes prefixes ([lead_atom]).
pub(crate) fn takes_bare_prefix<'t, E: Tree<'t>>(e: &E) -> bool {
    match e.node() {
        Some(Node::Named { symbol, .. }) => prefix_binds(symbol),
        Some(Node::Mul(a, _)) => lead_atom(&a, 1).is_some(),
        _ => false,
    }
}

/// The names of the first factor of a product, where a prefix before the product binds to it: a named unit of one
/// word ([is_atom](crate::names::is_atom)) that takes some prefix, `N` in `N·m`. `None` for one known by name only, one
/// that takes none (`min·V`, `kg·m²`) and anything in parentheses, which keep the prefix on the whole product.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "depth < MAX_UNIT_DEPTH, checked first"
)]
fn lead_atom<'t, E: Tree<'t>>(e: &E, depth: usize) -> Option<UnitNames<'t>> {
    if depth >= MAX_UNIT_DEPTH {
        return None;
    }
    match e.node()? {
        Node::Named {
            symbol,
            names: Some(names),
            ..
        } if !symbol.is_empty()
            && crate::names::is_atom(symbol)
            && !matches!(names.prefixes, PrefixPolicy::None) =>
        {
            Some(names)
        }
        Node::Mul(a, _) => lead_atom(&a, depth + 1),
        _ => None,
    }
}

/// Whether [write_unit] may write `prefix` on `unit` so that the text reads back: not on a named unit whose symbol is
/// no product, quotient or power and whose names don't allow the prefix (`min`, `g_n`, `kgf`, `Ci`), nor on a named
/// unit known by its name or symbol only (`g` that may be standard gravity would read as `mg`), nor bare on a
/// compound symbol or a product whose first factor doesn't take it (`°/s`, `km/h`). A value in such a unit is written
/// in the unit itself instead (`0.005 min`). A ratio, a prefix moved inside (`mm²`, `cm³/s`) and a compound unit
/// whose prefix goes on the whole of it in parentheses (`m(kg·m²)`) keep it. `Fixed`'s `Display` follows it, and a
/// writer of a unit known at run time does too (IO-24): `9000` centidegrees is `90 °`.
pub fn prefix_allowed<'t, E: Tree<'t>>(prefix: Prefix, unit: &E) -> bool {
    if prefix == Prefix::Unit || is_ratio(unit) || moved(prefix, unit).is_some() {
        return true;
    }
    match unit.node() {
        Some(Node::Named {
            symbol,
            names: Some(names),
            ..
        }) if !symbol.contains(['/', '·']) && !symbol.contains(EXPONENT) => {
            names.prefixes.allows(prefix)
        }
        // known by its name or symbol only: nothing says which prefixes it takes
        Some(Node::Named { names: None, .. }) => false,
        Some(Node::Named { symbol, .. }) if prefix_binds(symbol) => {
            lead_policy(symbol).is_none_or(|p| p.allows(prefix))
        }
        Some(Node::Mul(a, _)) => lead_atom(&a, 1).is_none_or(|n| n.prefixes.allows(prefix)),
        _ => true,
    }
}

/// The prefixes of the first factor of a compound symbol (`°` in `°/s`, `km` in `km/h`), where this crate names a unit
/// of that symbol; `None` where it names none.
pub(crate) fn lead_policy(symbol: &str) -> Option<PrefixPolicy> {
    let lead = symbol.split(['/', '·']).next()?;
    LEADS
        .iter()
        .find(|(symbol, _)| *symbol == lead)
        .map(|&(_, prefixes)| prefixes)
}

/// The symbol of every unit of this crate and the prefixes it takes: what [lead_policy] reads. A table of its own, as
/// [units::ALL](crate::units::ALL) would link the whole definition of each unit into a firmware that prints one,
/// 400 B each.
#[expect(
    clippy::indexing_slicing,
    reason = "evaluated at compile time, i < the length of both"
)]
static LEADS: [(&str, PrefixPolicy); crate::units::ALL.len()] = {
    let mut leads = [("", PrefixPolicy::None); crate::units::ALL.len()];
    let mut i = 0;
    while i < leads.len() {
        let UnitExpr::Named(def) = crate::units::ALL[i] else {
            panic!("a unit of units::ALL has no definition");
        };
        leads[i] = (def.names.symbol, def.names.prefixes);
        i += 1;
    }
    leads
};

/// The superscripts of an exponent in a symbol.
const EXPONENT: [char; 11] = ['⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹', '⁻'];

/// Whether a prefix written straight before `symbol` means the prefix times the unit: `mV`, `mm/s`, `mN·m`. Not where
/// the first factor has an exponent (`mm²` is (mm)², 10⁻⁶ m², and `mm³/s` is 10⁻⁹ m³/s) or already has a prefix
/// (`kg/m³`, `kgf`): such a unit takes it on the whole of it in parentheses, `m(m²)`, as a compound unit does, unless
/// [moved] finds the form people write.
pub(crate) fn prefix_binds(symbol: &str) -> bool {
    let lead = symbol.split(['/', '·']).next().unwrap_or(symbol);
    !lead.starts_with("kg") && !lead.contains(EXPONENT)
}

/// The powers of ten that move inside a square metre: dm², cm², mm², µm², nm², km². Other prefixes aren't used on a
/// power (hm² is 10⁴ m², but nobody reads it), so such a scale stays on the whole unit.
const AREA_PREFIXES: [i8; 6] = [-1, -2, -3, -6, -9, 3];

/// The powers of ten that move inside a cubic metre: dm³, cm³, mm³, µm³, nm³. A km³ is rare, a dam³ rarer.
const VOLUME_PREFIXES: [i8; 5] = [-1, -2, -3, -6, -9];

/// The powers of ten that move inside a reciprocal metre: cm⁻¹ (a wavenumber in spectroscopy), mm⁻¹, µm⁻¹, nm⁻¹, km⁻¹.
const RECIPROCAL_PREFIXES: [i8; 5] = [-2, -3, -6, -9, 3];

/// A scale on a unit with a power of the metre, as people write it. The unit and its [Magnitude](crate::Magnitude)
/// don't change, only the text.
#[derive(Copy, Clone, Debug, PartialEq)]
pub(crate) enum Moved<'a> {
    /// The prefix binds to the first factor and the power applies to the prefixed unit (SI Brochure, 9th ed., §3):
    /// 10⁻⁶ m³ with `Centi` here is `cm³`, 10⁻⁶ V² with `Milli` is `mV²`.
    Inside(Prefix),
    /// A quotient written out: `µ`, `S`, `c`, `m` is `µS/cm`, and `""`, `dB`, `k`, `m` is `dB/km`.
    Quotient(&'static str, &'a str, &'static str, &'a str),
}

/// How `prefix` on `unit` is written when it doesn't go on the whole of it: a power of ten `k` on a unit whose first
/// factor has a power `n` other than 1 moves inside as `10^(k/n)` where `n` divides `k` and that prefix is one people
/// use with the power ([inside]). `None` otherwise: [write_unit] then keeps the prefix on the whole unit, `k(m³)`,
/// `da(m²)`, or the scale after the number where it has no symbol, `·10⁴ m²`. Works for a scale without a prefix's
/// name too: 10⁻⁴ m² is `cm²`.
///
/// A quotient goes on through [on_quotient] when no power comes first.
pub(crate) fn moved<'t, E: Tree<'t>>(prefix: Prefix, unit: &E) -> Option<Moved<'t>> {
    match inside(prefix, unit) {
        Some(inner) => Some(Moved::Inside(inner)),
        None => on_quotient(prefix, unit),
    }
}

/// The prefix on the first factor that stands for `prefix` on `unit`, see [moved]: 10⁻⁶ m³ is `Centi`. On a power of
/// the metre the prefixes people use with that power ([AREA_PREFIXES], [VOLUME_PREFIXES], [RECIPROCAL_PREFIXES]); on a
/// power of another unit those by thousands that its names allow (`mV²`, `kHz⁻¹`), never on `ft³` or `in²`, which
/// take none, nor on a named unit of another symbol with a power, which says nothing of its first factor's prefixes.
pub(crate) fn inside<'t, E: Tree<'t>>(prefix: Prefix, unit: &E) -> Option<Prefix> {
    let k = prefix.pow10()?;
    let lead = powered(unit, 0)?;
    if k.checked_rem(lead.n)? != 0 {
        return None;
    }
    let inner = k.checked_div(lead.n)?;
    let used = if lead.metre {
        match lead.n {
            2 | -2 => AREA_PREFIXES.contains(&inner),
            3 | -3 => VOLUME_PREFIXES.contains(&inner),
            -1 => RECIPROCAL_PREFIXES.contains(&inner),
            _ => false,
        }
    } else {
        inner != 0
            && inner.checked_rem(3)? == 0
            && lead
                .prefixes
                .is_some_and(|p| Prefix::si_from_pow10(inner).is_some_and(|q| p.allows(q)))
    };
    if used {
        Prefix::si_from_pow10(inner)
    } else {
        None
    }
}

/// `L`, `mL` and `µL` read on the markers `Volume` and `VolumetricFlow` themselves, which `{}` writes in cubic metres:
/// what follows the metres in the symbol (`""`, `/s`). Any other unit of the dimension was spelled by its author
/// (`Per<Volume, Second>`, a kind of its own, `Litre`, which has its own prefixes) and reads in its own spelling.
pub(crate) fn litre_rest<'t, E: Tree<'t>>(unit: &E) -> Option<&'t str> {
    let Node::Named {
        crate_name: Some(env!("CARGO_CRATE_NAME")),
        name,
        symbol,
        scale: Some(Magnitude::ONE),
        ..
    } = unit.node()?
    else {
        return None;
    };
    if !matches!(
        (name, symbol),
        ("Volume", "m³") | ("VolumetricFlow", "m³/s")
    ) {
        return None;
    }
    symbol.strip_prefix("m³")
}

/// A quotient with a plain numerator: a marker's `S/m` or a tree's `Per<Decibel, Meter>`, taken apart.
#[derive(Copy, Clone, Debug)]
pub(crate) struct Quotient<'a> {
    /// The numerator's symbol: `S`, `dB`, `kg`.
    pub(crate) num: &'a str,
    /// The denominator's symbol where it is one plain factor; `√Hz` or `(rad/s)` is `None`.
    pub(crate) den: Option<&'a str>,
    /// Whether the numerator is an SI unit, so a prefix before it, or a kilogram's in place of its `k`, means what it says.
    pub(crate) takes_prefix: bool,
    /// The prefixes the numerator takes, where it is a marker of its own: the byte's binary ones (`KiB/s`). `None` for
    /// a marker named as a whole (`m/s`), which [takes_prefix](Self::takes_prefix) alone decides.
    pub(crate) prefixes: Option<PrefixPolicy>,
    /// The marker of the whole quotient, for a tree `""`: `Density`.
    marker: &'a str,
}

/// [Quotient] of `unit`. `None` for what isn't one, or has a numerator with a power, a compound or nothing in it
/// (`m²/s`, `N·m/s`, `/K`), and for a unit known by name only: nothing says what its `m` is.
pub(crate) fn quotient<'t, E: Tree<'t>>(unit: &E) -> Option<Quotient<'t>> {
    let (num, den, takes_prefix, prefixes, marker) = match unit.node()? {
        Node::Named {
            name,
            symbol,
            dim: Some(_),
            scale: Some(Magnitude::ONE),
            ..
        } => {
            let (num, den) = symbol.split_once('/')?;
            (num, plain(den), true, None, name)
        }
        Node::Div(a, b) => {
            let Node::Named {
                symbol,
                names,
                dim: Some(_),
                scale: Some(scale),
                ..
            } = a.node()?
            else {
                return None;
            };
            if matches!(b.node()?, Node::Named { dim: None, .. }) {
                return None;
            }
            // a power of ten of SI, or a unit that takes prefixes of its own at another scale: the byte, 8 bit
            let prefixes = names.map(|n| n.prefixes);
            let si = scale.as_pow10().is_some()
                || prefixes.is_some_and(|p| !matches!(p, PrefixPolicy::None));
            (symbol, den_symbol(&b), si, prefixes, "")
        }
        _ => return None,
    };
    let plain_num = !num.is_empty() && !num.contains(['/', '·', '(']);
    plain_num.then_some(Quotient {
        num,
        den,
        takes_prefix: takes_prefix && (num == "kg" || prefix_binds(num)) && !is_level(num),
        prefixes,
        marker,
    })
}

/// The symbol of a denominator that is one plain factor: a tree's `m` has to be a metre, `s` a second and `Hz` a hertz.
fn den_symbol<'t, E: Tree<'t>>(e: &E) -> Option<&'t str> {
    match e.node()? {
        Node::Named { symbol, dim, .. } => {
            let dim = dim?;
            let known = match symbol {
                "m" => dim.m() == Exp::ONE,
                "s" => dim.s() == Exp::ONE,
                "Hz" => dim.s() == Exp::int(-1),
                _ => true,
            };
            plain(symbol).filter(|_| known)
        }
        Node::Pow(a, n @ (2 | 3)) => match a.node()? {
            Node::Named {
                symbol: "m",
                dim: Some(dim),
                ..
            } if dim.m() == Exp::ONE => Some(if n == 2 { "m²" } else { "m³" }),
            _ => None,
        },
        _ => None,
    }
}

/// `s` where it is one factor, no `/`, `·` or parenthesis in it.
fn plain(s: &str) -> Option<&str> {
    (!s.contains(['/', '·', '('])).then_some(s)
}

/// `dB` and `Np`: on a quotient the prefix goes on what is under them, [on_quotient].
fn is_level(symbol: &str) -> bool {
    matches!(symbol, "dB" | "Np")
}

/// The power of the denominator's own unit that a prefix on it is raised to, and the prefixes used on it: the powers of
/// ten of `km`, `cm`, `mm`, `µm`, `nm`; a `hm` isn't read or written. `None` for a denominator that takes none.
pub(crate) fn den_prefixes(den: &str) -> Option<(i8, &'static [i8])> {
    Some(match den {
        "m" => (1, &[3, -2, -3, -6, -9]),
        "m²" => (2, &AREA_PREFIXES),
        "m³" => (3, &VOLUME_PREFIXES),
        "Hz" => (1, &[3, 6, 9]),
        "s" | "L" => (1, &[-3, -6, -9]),
        _ => return None,
    })
}

/// A prefix written before the numerator with an engineering power of ten, `10^a`: the case of [on_quotient] where the
/// denominator takes one too.
fn engineering(a: i8) -> Option<&'static str> {
    let whole = a.checked_rem(3)? == 0 && (-12..=12).contains(&a);
    whole
        .then(|| Prefix::si_from_pow10(a))
        .flatten()
        .map(|p| p.symbol())
}

/// A power of ten on a quotient, as people write it. The first of these that fits; the book's "Prefixes on quotients"
/// has the table of cases.
///
/// 1. `dB` and `Np` take no prefix on a quotient, it goes into the denominator ([den_prefixes]): `dB/km`, `Np/km`,
///    `dB/MHz`, `dB/ms`. `dB/100 m` has no prefix, so 10⁻² keeps its form.
/// 2. Over `m` and `m²`, `cm` or `cm²` where that leaves an engineering prefix on the numerator: `µS/cm`, `kV/cm`,
///    `mW/cm²`.
/// 3. 10⁶ over `m²` is `mm²`: `A/mm²`.
/// 4. The numerator takes the prefix: `mV/m`, `nV/√Hz`, `kB/s`, and `g` stands for `kg` from `g/m³` down to `ng/s`.
/// 5. A binary prefix goes on a numerator that takes it, and only there: `KiB/s`, `Mibit/s`.
///
/// `None` otherwise, for a prefix the numerator doesn't take, and for a marker where rule 5 is what [write_unit]
/// writes anyway.
fn on_quotient<'t, E: Tree<'t>>(prefix: Prefix, unit: &E) -> Option<Moved<'t>> {
    let q = quotient(unit)?;
    let numerator_takes = q.prefixes.is_none_or(|p| p.allows(prefix));
    let Some(k) = prefix.pow10() else {
        let binary =
            q.prefixes.is_some() && q.takes_prefix && q.marker.is_empty() && prefix.is_named();
        return (binary && numerator_takes).then_some(Moved::Inside(prefix));
    };
    if k == 0 {
        return None;
    }
    if is_level(q.num) {
        let den = q.den?;
        let (_, used) = den_prefixes(den).filter(|_| den != "L")?;
        let p = used
            .contains(&k.checked_neg()?)
            .then(|| Prefix::si_from_pow10(k.checked_neg()?))??;
        return Some(Moved::Quotient("", q.num, p.symbol(), den));
    }
    if !q.takes_prefix {
        return None;
    }
    // the gram is what a prefix goes on: 10⁻³ kg is g
    let (num, base) = if q.num == "kg" {
        ("g", k.checked_add(3)?)
    } else {
        (q.num, k)
    };
    if let Some(den) = q.den {
        // what cm or cm² takes off the scale
        let cm = match den {
            "m" => 2,
            "m²" => 4,
            _ => 0,
        };
        let per_cm = (cm != 0)
            .then(|| engineering(base.checked_sub(cm)?))
            .flatten();
        if let Some(head) = per_cm {
            return Some(Moved::Quotient(head, num, "c", den));
        }
        if den == "m²" && k == 6 {
            return Some(Moved::Quotient("", q.num, "m", den));
        }
        if q.num == "kg" {
            return (base <= 0)
                .then(|| engineering(base))?
                .map(|head| Moved::Quotient(head, num, "", den));
        }
    }
    (q.marker.is_empty() && q.num != "kg" && prefix.is_named() && numerator_takes)
        .then_some(Moved::Inside(prefix))
}

/// The first factor of a unit when it has a power other than 1: [powered].
struct Powered {
    /// The power: 2 for `m²/s`, -1 for `m⁻¹`.
    n: i8,
    /// Whether the factor is the metre, which takes the prefixes people use with each power.
    metre: bool,
    /// The prefixes of the factor where it is a named unit of its own (`V` in `V²`); `None` where the power is part
    /// of a named unit's symbol, whose first factor only the metre's dimension identifies.
    prefixes: Option<PrefixPolicy>,
}

/// The first factor of `e` and its power, where the symbol starts with a unit to a power other than 1 and nothing
/// before it that a prefix would have to go past (a parenthesis, as in `(m³/s)/s`): `m` and 3 in `m³/s` or a tree
/// `Pow<Meter, 3>`, `V` and 2 in `Pow<Volt, 2>`. A named unit's symbol counts only where its first factor is the metre
/// and the dimension says so.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "depth < MAX_UNIT_DEPTH, checked first"
)]
fn powered<'t, E: Tree<'t>>(e: &E, depth: usize) -> Option<Powered> {
    if depth >= MAX_UNIT_DEPTH {
        return None;
    }
    match e.node()? {
        Node::Named { symbol, dim, .. } => {
            let lead = symbol.split(['/', '·']).next()?;
            let n = superscript_power(lead.strip_prefix('m')?)?;
            (n != 1 && dim?.m() == Exp::int(n)).then_some(Powered {
                n,
                metre: true,
                prefixes: None,
            })
        }
        Node::Pow(a, n) if n != 0 && n != 1 => match a.node()? {
            Node::Named {
                symbol,
                names,
                dim: Some(dim),
                ..
            } if !symbol.is_empty() && crate::names::is_atom(symbol) => Some(Powered {
                n,
                metre: symbol == "m" && dim.m() == Exp::ONE,
                prefixes: names.map(|names| names.prefixes),
            }),
            _ => None,
        },
        // as write_symbol parenthesises them
        Node::Div(a, _) if !matches!(a.node()?, Node::Div(..)) => powered(&a, depth + 1),
        Node::Mul(a, _)
            if a.node()
                .is_some_and(|n| !is_compound(&n) || matches!(n, Node::Mul(..))) =>
        {
            powered(&a, depth + 1)
        }
        _ => None,
    }
}

/// The power of a unit's first factor and whether it is the metre: 2 and `true` for `m²/s`, 2 and `false` for `V²`,
/// 1 and `false` for `m/s` or a unit whose first factor has no power a prefix could go inside ([powered]).
pub(crate) fn lead_power<'t, E: Tree<'t>>(e: &E) -> (i8, bool) {
    powered(e, 0).map_or((1, false), |p| (p.n, p.metre))
}

/// The power `s` writes in superscripts, `⁻²` is -2; `None` for anything else, nothing included.
fn superscript_power(s: &str) -> Option<i8> {
    let (neg, digits) = match s.strip_prefix('⁻') {
        Some(rest) => (true, rest),
        None => (false, s),
    };
    if digits.is_empty() {
        return None;
    }
    let mut n: i8 = 0;
    for c in digits.chars() {
        let d = EXPONENT.iter().take(10).position(|&x| x == c)?;
        n = n.checked_mul(10)?.checked_add(i8::try_from(d).ok()?)?;
    }
    if neg { n.checked_neg() } else { Some(n) }
}

#[expect(
    clippy::arithmetic_side_effects,
    reason = "depth < MAX_UNIT_DEPTH, checked first"
)]
fn same_at<'s, 't, A: Tree<'s>, B: Tree<'t>>(a: &A, b: &B, depth: usize) -> bool {
    if depth >= MAX_UNIT_DEPTH {
        return false;
    }
    let (Some(a), Some(b)) = (a.node(), b.node()) else {
        return false;
    };
    let d = depth + 1;
    match (a, b) {
        (
            Node::Named {
                crate_name: k1,
                name: n1,
                symbol: s1,
                names: _,
                dim: d1,
                scale: c1,
            },
            Node::Named {
                crate_name: k2,
                name: n2,
                symbol: s2,
                names: _,
                dim: d2,
                scale: c2,
            },
        ) => k1 == k2 && n1 == n2 && s1 == s2 && d1 == d2 && c1 == c2,
        (Node::Mul(a1, b1), Node::Mul(a2, b2)) | (Node::Div(a1, b1), Node::Div(a2, b2)) => {
            same_at(&a1, &a2, d) && same_at(&b1, &b2, d)
        }
        (Node::Pow(a1, n1), Node::Pow(a2, n2)) => n1 == n2 && same_at(&a1, &a2, d),
        (Node::Sqrt(a1), Node::Sqrt(a2)) => same_at(&a1, &a2, d),
        _ => false,
    }
}

/// The prefix and the unit's symbol, as written after a number: ` mV`, ` kg`, ` %` for a ratio in `Centi`,
/// ` k(N·m/(rad/s))` for a compound unit, ` mN·m` for a product whose first factor takes the prefix. A power of ten on
/// a unit with a power goes inside where people write it so: ` mm²` for `Micro` on m², ` cm³` and
/// ` cm³/kg` for `Micro` on m³ and m³/kg, ` mV²` for `Micro` on V². A scale on a quotient goes where people write it:
/// ` dB/km`, ` mg/m³`, ` µS/cm`.
pub fn write_unit<'t, E: Tree<'t>>(
    prefix: Prefix,
    unit: &E,
    f: &mut fmt::Formatter<'_>,
) -> fmt::Result {
    match moved(prefix, unit) {
        Some(Moved::Inside(p)) => {
            write!(f, " {}", p.symbol())?;
            return write_symbol(unit, f, 0);
        }
        Some(Moved::Quotient(head, num, under, den)) => {
            return write!(f, " {head}{num}/{under}{den}");
        }
        None => {}
    }
    if !prefix.is_named() {
        // a factor without a symbol: after the number, then the unit
        write!(f, "{prefix}")?;
        return write_unit(Prefix::Unit, unit, f);
    }
    if is_ratio(unit) || no_symbol(unit) {
        return match prefix {
            Prefix::Unit => Ok(()),
            Prefix::Centi => f.write_str(" %"),
            Prefix::Milli => f.write_str(" ‰"),
            Prefix::Micro => f.write_str(" ppm"),
            Prefix::Nano => f.write_str(" ppb"),
            p => match p.pow10() {
                Some(e) => write!(f, "e{e}"),
                None => write!(f, " {}", p.symbol()),
            },
        };
    }
    f.write_str(" ")?;
    match (prefix, takes_bare_prefix(unit)) {
        (Prefix::Unit, _) => write_symbol(unit, f, 0),
        (p, true) => {
            f.write_str(p.symbol())?;
            write_symbol(unit, f, 0)
        }
        (p, false) => {
            write!(f, "{}(", p.symbol())?;
            write_symbol(unit, f, 0)?;
            f.write_str(")")
        }
    }
}

/// A named unit without a symbol: a ratio, or [NoUnit](crate::format::NoUnit), after which nothing is written.
fn no_symbol<'t, E: Tree<'t>>(unit: &E) -> bool {
    matches!(unit.node(), Some(Node::Named { symbol: "", .. }))
}

/// Writes a tree with one of the functions above, for `impl Display` returns.
struct Show<T>(T, fn(&T, &mut fmt::Formatter<'_>, usize) -> fmt::Result);

impl<T> fmt::Display for Show<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        (self.1)(&self.0, f, 0)
    }
}
