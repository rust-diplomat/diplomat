//! `OpaqueThinVec::iter` returns an owned `OpaqueThinIter<'a>` borrowing the vec.
//! Its `next` cannot be called yet: see `borrow_check/fail/opaque_thin_iter_next.rs`.

// Links in the `extern "C"` functions that the bindings call.
use diplomat_feature_tests as _;

use diplomat_feature_tests_rust::OpaqueThinVec;

#[test]
fn iter() {
    let vec = OpaqueThinVec::create(&[1], &[1.5], b"c");
    let iter = vec.iter();
    drop(iter);
    assert_eq!(vec.len(), 1);
}
