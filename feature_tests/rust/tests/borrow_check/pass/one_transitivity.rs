//! `One::transitivity` holds `hold`, not `nohold` ("Holds" in `feature_tests/src/lifetimes.rs`): the
//! result lives as long as what it holds. `One` has no constructor, so this only
//! checks the signature.
use diplomat_feature_tests as _;
use diplomat_feature_tests_rust::{DiplomatBox, One, Two};

fn check<'h, 'n>(hold: &'h One<'h>, nohold: &'n One<'n>) -> DiplomatBox<One<'h>> {
    One::transitivity(hold, nohold)
}

fn main() {
    let _ = check;
}
