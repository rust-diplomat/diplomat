//! `Foo::get_bar` returns a `Bar` borrowing the `Foo`.

// Links in the `extern "C"` functions that the bindings call.
use diplomat_feature_tests as _;

use diplomat_feature_tests_rust::Foo;

#[test]
fn get_bar() {
    let s = String::from("hello");
    let foo = Foo::new(s.as_bytes());
    let bar1 = foo.get_bar();
    let bar2 = foo.get_bar();
    assert!(!core::ptr::eq(&*bar1, &*bar2));
}
