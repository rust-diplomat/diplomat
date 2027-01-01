//! `OpaqueThinVec::get` returns `Option<&OpaqueThin>` borrowed from the vec.

// Links in the `extern "C"` functions that the bindings call.
use diplomat_feature_tests as _;

use diplomat_feature_tests_rust::OpaqueThinVec;

#[test]
fn get() {
    let vec = OpaqueThinVec::create(&[1, 2], &[1.5, 2.5], b"c");
    let second = vec.get(1).expect("expected Some");
    assert_eq!((second.a(), second.b()), (2, 2.5));
    // Borrows of the same element are the same object in the library
    assert!(core::ptr::eq(vec.get(1).unwrap(), second));
    assert!(vec.get(2).is_none());
}
