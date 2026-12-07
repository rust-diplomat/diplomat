//! `RefList::node` borrows its parameter, so the list cannot outlive it.
use diplomat_feature_tests as _;
use diplomat_feature_tests_rust::{DiplomatBox, RefList, RefListParameter};

fn node(data: &RefListParameter) -> DiplomatBox<RefList<'static>> {
    RefList::node(data)
}

fn main() {
    let _ = node;
}
