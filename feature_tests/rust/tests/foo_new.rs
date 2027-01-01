//! `Foo::new` builds a `Foo` borrowing the given bytes.

// Links in the `extern "C"` functions that the bindings call.
use diplomat_feature_tests as _;

use diplomat_feature_tests_rust::Foo;

#[test]
fn new() {
    let s = String::from("hello");
    let a = Foo::new(s.as_bytes());
    let b = Foo::new(s.as_bytes());
    assert!(!core::ptr::eq(&*a, &*b));
}
