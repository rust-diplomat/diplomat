//! `#[diplomat::bridge]` has rustc check that an opaque's lifetimes can be
//! shortened, unless it is marked `#[diplomat::invariant]`.

#[test]
fn variance_check() {
    let t = trybuild::TestCases::new();
    t.compile_fail("tests/variance_check/fail/*.rs");
}
