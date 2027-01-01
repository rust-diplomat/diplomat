//! `OpaqueThinVec::first` returns `Option<&OpaqueThin>` borrowed from the vec.

// Links in the `extern "C"` functions that the bindings call.
use diplomat_feature_tests as _;

use diplomat_feature_tests_rust::OpaqueThinVec;

#[test]
fn first() {
    let vec = OpaqueThinVec::create(&[1, 2], &[1.5, 2.5], b"c");
    let first = vec.first().expect("expected Some");
    assert_eq!((first.a(), first.b()), (1, 1.5));

    let empty = OpaqueThinVec::create(&[], &[], b"");
    assert!(empty.first().is_none());
}
