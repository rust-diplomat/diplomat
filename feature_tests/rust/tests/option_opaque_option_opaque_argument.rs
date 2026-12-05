//! `OptionOpaque::option_opaque_argument` takes `Option<&OptionOpaque>`.

// Links in the `extern "C"` functions that the bindings call.
use diplomat_feature_tests as _;

use diplomat_feature_tests_rust::OptionOpaque;

#[test]
fn option_opaque_argument() {
    let opaque = OptionOpaque::new(5).unwrap();
    assert!(OptionOpaque::option_opaque_argument(Some(&opaque)));
    assert!(!OptionOpaque::option_opaque_argument(None));
}
