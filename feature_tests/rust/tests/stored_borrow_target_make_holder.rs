//! `StoredBorrowTarget::make_holder` returns a `StoredBorrowHolder<'a>` borrowing the
//! target. The holder is `#[diplomat::invariant]`.

// Links in the `extern "C"` functions that the bindings call.
use diplomat_feature_tests as _;

use diplomat_feature_tests_rust::StoredBorrowTarget;

#[test]
fn make_holder() {
    let target = StoredBorrowTarget::create();
    let holder1 = target.make_holder();
    let holder2 = target.make_holder();
    assert!(!core::ptr::eq(&*holder1, &*holder2));
}
