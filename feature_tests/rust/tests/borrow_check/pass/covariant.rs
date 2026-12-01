//! The lifetime of an opaque marked `#[diplomat::covariant]` can be shortened.
use diplomat_feature_tests_rust::Foo;

fn shorten<'short, 'long: 'short>(foo: &'short Foo<'long>) -> &'short Foo<'short> {
    foo
}

fn main() {}
