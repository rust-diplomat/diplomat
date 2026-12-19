//! `One::cycle` holds `hold`, not `nohold` ("Holds" in `feature_tests/src/lifetimes.rs`): the
//! result lives as long as what it holds. `One` has no constructor, so this only
//! checks the signature.
use diplomat_feature_tests as _;
use diplomat_feature_tests_rust::{DiplomatBox, One, Two};

fn check<'h, 'n>(hold: &Two<'n, 'h>, nohold: &'n One<'n>) -> DiplomatBox<One<'h>> {
    One::cycle(hold, nohold)
}

fn main() {
    let _ = check;
}
