//! An opaque with lifetimes can be used while everything it borrows is alive.
use diplomat_feature_tests as _;
use diplomat_feature_tests_rust::Foo;

fn main() {
    let s = String::from("hello");
    let foo = Foo::new(s.as_bytes());
    let bar = foo.get_bar();
    let _ = bar.foo();
    drop(bar);
    drop(foo);
    drop(s);
}
