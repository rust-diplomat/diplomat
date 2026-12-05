//! `StoredBorrowTarget::create`, and dropping it frees it in the library. Alone in
//! its file: the drop count is global, and tests in one file run in parallel.

// Links in the `extern "C"` functions that the bindings call.
use diplomat_feature_tests as _;

use diplomat_feature_tests_rust::StoredBorrowTarget;

#[test]
fn create() {
    StoredBorrowTarget::reset_drop_count();
    let target = StoredBorrowTarget::create();
    assert_eq!(StoredBorrowTarget::drop_count(), 0);
    drop(target);
    assert_eq!(StoredBorrowTarget::drop_count(), 1);
}
