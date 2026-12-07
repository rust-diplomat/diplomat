//! `One::diamond_and_nested_types` holds `a`, `b`, `c` and `d`, not `nohold` ("Holds" in `feature_tests/src/lifetimes.rs`): the
//! result lives as long as what it holds. `One` has no constructor, so this only
//! checks the signature.
use diplomat_feature_tests as _;
use diplomat_feature_tests_rust::{DiplomatBox, One, Two};

fn check<'h>(
    a: &One<'h>,
    b: &One<'h>,
    c: &One<'h>,
    d: &One<'h>,
    nohold: &One<'_>,
) -> DiplomatBox<One<'h>> {
    One::diamond_and_nested_types(a, b, c, d, nohold)
}

fn main() {
    let _ = check;
}
