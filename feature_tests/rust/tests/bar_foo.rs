//! `Bar::foo` returns the `Foo` the `Bar` was made from.

// Links in the `extern "C"` functions that the bindings call.
use diplomat_feature_tests as _;

use diplomat_feature_tests_rust::Foo;

#[test]
fn foo() {
    let s = String::from("hello");
    let foo = Foo::new(s.as_bytes());
    let bar = foo.get_bar();
    assert!(core::ptr::eq(bar.foo(), &*foo));
}
