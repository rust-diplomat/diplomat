//! `OptionOpaque::new` returns `Option<DiplomatBox<_>>`.

// Links in the `extern "C"` functions that the bindings call.
use diplomat_feature_tests as _;

use diplomat_feature_tests_rust::OptionOpaque;

#[test]
fn new() {
    let opaque = OptionOpaque::new(5).expect("expected Some");
    opaque.assert_integer(5);
}
