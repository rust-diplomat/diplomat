//! An optional borrow cannot outlive its owner either.
use diplomat_feature_tests as _;
use diplomat_feature_tests_rust::OptionOpaque;

fn borrow() -> Option<&'static OptionOpaque> {
    let opaque = OptionOpaque::new(5).unwrap();
    opaque.returns_some_self()
}

fn main() {
    borrow().unwrap().assert_integer(5);
}
