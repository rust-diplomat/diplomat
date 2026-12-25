//! `Opaque::try_from_utf8` returns `None` for invalid UTF-8.

// Links in the `extern "C"` functions that the bindings call.
use diplomat_feature_tests as _;

use diplomat_feature_tests_rust::Opaque;

#[test]
fn try_from_utf8() {
    assert!(Opaque::try_from_utf8(b"hello").is_some());
    assert!(Opaque::try_from_utf8(b"\xff").is_none());
}
