//! The lifetime of an opaque marked `#[diplomat::invariant]` cannot be shortened.
use diplomat_feature_tests_rust::StoredBorrowHolder;

fn shorten<'short, 'long: 'short>(
    holder: &'short StoredBorrowHolder<'long>,
) -> &'short StoredBorrowHolder<'short> {
    holder
}

fn main() {}
