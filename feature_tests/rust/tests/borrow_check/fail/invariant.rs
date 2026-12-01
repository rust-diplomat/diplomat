//! The lifetime of an opaque cannot be shortened unless it is marked
//! `#[diplomat::covariant]`, since the library does not say whether that is safe.
use diplomat_feature_tests_rust::One;

fn shorten<'short, 'long: 'short>(one: &'short One<'long>) -> &'short One<'short> {
    one
}

fn main() {}
