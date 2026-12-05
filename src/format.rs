//! Quantities written as text: the prefix a value is written in, chosen from its size and its unit, shared by
//! [Exact](crate::Exact)'s `Display` and every other writer that picks a prefix.

pub(crate) mod choose;
pub(crate) mod number;
