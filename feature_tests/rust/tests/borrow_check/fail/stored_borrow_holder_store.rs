//! Known limitation: `StoredBorrowHolder::store(&'a self, ..)` cannot be called on
//! an owned `StoredBorrowHolder<'a>`, even with a target that lives long enough. It
//! borrows the holder for all of `'a`, and the `Drop` of `DiplomatBox` needs `'a`
//! to still be alive when it runs.
use diplomat_feature_tests as _;
use diplomat_feature_tests_rust::StoredBorrowTarget;

fn main() {
    let target = StoredBorrowTarget::create();
    let other = StoredBorrowTarget::create();
    let holder = target.make_holder();
    holder.store(&other);
}
