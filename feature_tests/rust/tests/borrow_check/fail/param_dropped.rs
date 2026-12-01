//! A parameter cannot be dropped while the opaque built from it is still used.
use diplomat_feature_tests as _;
use diplomat_feature_tests_rust::Foo;

fn main() {
    let s = String::from("hello");
    let foo = Foo::new(s.as_bytes());
    drop(s);
    let _ = foo.get_bar();
}
