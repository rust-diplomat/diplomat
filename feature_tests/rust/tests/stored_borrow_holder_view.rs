//! `StoredBorrowHolder::view` returns `&self`.

// Links in the `extern "C"` functions that the bindings call.
use diplomat_feature_tests as _;

use diplomat_feature_tests_rust::StoredBorrowTarget;

#[test]
fn view() {
    let target = StoredBorrowTarget::create();
    let holder = target.make_holder();
    assert!(core::ptr::eq(holder.view(), &*holder));
}
