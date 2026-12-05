//! The lifetime of an opaque can be shortened by default: `#[diplomat::bridge]` has
//! rustc check in the library that this is sound.
use diplomat_feature_tests_rust::Foo;

fn shorten<'short, 'long: 'short>(foo: &'short Foo<'long>) -> &'short Foo<'short> {
    foo
}

fn main() {}
