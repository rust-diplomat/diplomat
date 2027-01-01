//! `One::diamond_bottom` holds `bottom` only ("Holds" in `feature_tests/src/lifetimes.rs`): the
//! result lives as long as what it holds. `One` has no constructor, so this only
//! checks the signature.
use diplomat_feature_tests as _;
use diplomat_feature_tests_rust::{DiplomatBox, One, Two};

fn check<'h>(
    top: &One<'_>,
    left: &One<'_>,
    right: &One<'_>,
    bottom: &One<'h>,
) -> DiplomatBox<One<'h>> {
    One::diamond_bottom(top, left, right, bottom)
}

fn main() {
    let _ = check;
}
