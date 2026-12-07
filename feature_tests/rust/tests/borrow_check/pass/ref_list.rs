//! `RefList::node` borrows its parameter for as long as the list lives.
//! `RefListParameter` has no constructor, so this only checks the signature.
use diplomat_feature_tests as _;
use diplomat_feature_tests_rust::{DiplomatBox, RefList, RefListParameter};

fn node<'p>(data: &'p RefListParameter) -> DiplomatBox<RefList<'p>> {
    RefList::node(data)
}

fn main() {
    let _ = node;
}
