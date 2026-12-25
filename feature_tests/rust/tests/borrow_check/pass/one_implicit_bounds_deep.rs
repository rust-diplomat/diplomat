//! `One::implicit_bounds_deep` holds `explicit_`, `implicit_1` and `implicit_2`, not `nohold` ("Holds" in `feature_tests/src/lifetimes.rs`): the
//! result lives as long as what it holds. `One` has no constructor, so this only
//! checks the signature.
use diplomat_feature_tests as _;
use diplomat_feature_tests_rust::{DiplomatBox, One, Two};

fn check<'h>(
    explicit_: &'h One<'h>,
    implicit_1: &'h One<'h>,
    implicit_2: &'h One<'h>,
    nohold: &One<'_>,
) -> DiplomatBox<One<'h>> {
    One::implicit_bounds_deep(explicit_, implicit_1, implicit_2, nohold)
}

fn main() {
    let _ = check;
}
