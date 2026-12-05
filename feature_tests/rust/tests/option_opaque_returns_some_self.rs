//! `OptionOpaque::returns_some_self` returns `Some(&self)`.

// Links in the `extern "C"` functions that the bindings call.
use diplomat_feature_tests as _;

use diplomat_feature_tests_rust::OptionOpaque;

#[test]
fn returns_some_self() {
    let opaque = OptionOpaque::new(5).unwrap();
    let borrowed = opaque.returns_some_self().expect("expected Some");
    assert!(core::ptr::eq(borrowed, &*opaque));
}
