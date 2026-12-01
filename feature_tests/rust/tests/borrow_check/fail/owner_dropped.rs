//! An opaque cannot be dropped while an opaque borrowing from it is still used.
use diplomat_feature_tests as _;
use diplomat_feature_tests_rust::Foo;

fn main() {
    let s = String::from("hello");
    let foo = Foo::new(s.as_bytes());
    let bar = foo.get_bar();
    drop(foo);
    let _ = bar.foo();
}
