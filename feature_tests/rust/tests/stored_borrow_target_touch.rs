//! `StoredBorrowTarget::touch` takes `&mut self`.

// Links in the `extern "C"` functions that the bindings call.
use diplomat_feature_tests as _;

use diplomat_feature_tests_rust::StoredBorrowTarget;

#[test]
fn touch() {
    let mut target = StoredBorrowTarget::create();
    target.touch();
    let _holder = target.make_holder();
}
