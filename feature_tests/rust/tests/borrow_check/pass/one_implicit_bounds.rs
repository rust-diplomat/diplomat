//! `One::implicit_bounds` holds `explicit_hold` and `implicit_hold`, not `nohold` ("Holds" in `feature_tests/src/lifetimes.rs`): the
//! result lives as long as what it holds. `One` has no constructor, so this only
//! checks the signature.
use diplomat_feature_tests as _;
use diplomat_feature_tests_rust::{DiplomatBox, One, Two};

fn check<'h>(
    explicit_hold: &'h One<'h>,
    implicit_hold: &'h One<'h>,
    nohold: &One<'_>,
) -> DiplomatBox<One<'h>> {
    One::implicit_bounds(explicit_hold, implicit_hold, nohold)
}

fn main() {
    let _ = check;
}
