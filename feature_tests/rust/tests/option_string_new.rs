//! `OptionString::new` returns `None` for invalid UTF-8.

// Links in the `extern "C"` functions that the bindings call.
use diplomat_feature_tests as _;

use diplomat_feature_tests_rust::OptionString;

#[test]
fn new() {
    assert!(OptionString::new(b"hello").is_some());
    assert!(OptionString::new(b"\xff").is_none());
}
