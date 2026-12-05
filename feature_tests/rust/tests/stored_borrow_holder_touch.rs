//! `StoredBorrowHolder::touch` takes `&mut self`.

// Links in the `extern "C"` functions that the bindings call.
use diplomat_feature_tests as _;

use diplomat_feature_tests_rust::StoredBorrowTarget;

#[test]
fn touch() {
    let target = StoredBorrowTarget::create();
    let mut holder = target.make_holder();
    holder.touch();
    assert!(core::ptr::eq(holder.view(), &*holder));
}
