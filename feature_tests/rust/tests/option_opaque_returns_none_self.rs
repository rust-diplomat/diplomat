//! `OptionOpaque::returns_none_self` returns `None`.

// Links in the `extern "C"` functions that the bindings call.
use diplomat_feature_tests as _;

use diplomat_feature_tests_rust::OptionOpaque;

#[test]
fn returns_none_self() {
    let opaque = OptionOpaque::new(5).unwrap();
    assert!(opaque.returns_none_self().is_none());
}
