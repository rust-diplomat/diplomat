// Links in the `extern "C"` functions that the bindings call.
use diplomat_feature_tests as _;

use diplomat_feature_tests_rust::OptionOpaque;

#[test]
fn owned_some() {
    let Some(opaque) = OptionOpaque::new(5) else {
        panic!("expected Some");
    };
    opaque.assert_integer(5);
}

#[test]
fn owned_none() {
    assert!(OptionOpaque::new_none().is_none());
}

#[test]
fn borrowed() {
    let opaque = OptionOpaque::new(5).unwrap();
    let Some(borrowed) = opaque.returns_some_self() else {
        panic!("expected Some");
    };
    assert!(core::ptr::eq(borrowed, &*opaque));
    assert!(opaque.returns_none_self().is_none());
}

#[test]
fn param() {
    let opaque = OptionOpaque::new(5).unwrap();
    assert!(OptionOpaque::option_opaque_argument(Some(&opaque)));
    assert!(!OptionOpaque::option_opaque_argument(None));
}
