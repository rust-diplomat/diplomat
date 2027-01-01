//! `OptionOpaque::new_none` returns `None` (a null pointer).

// Links in the `extern "C"` functions that the bindings call.
use diplomat_feature_tests as _;

use diplomat_feature_tests_rust::OptionOpaque;

#[test]
fn new_none() {
    assert!(OptionOpaque::new_none().is_none());
}
