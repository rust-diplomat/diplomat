//! `One::many_dependents` holds `a`, `b`, `c` and `d`, not `nohold` ("Holds" in `feature_tests/src/lifetimes.rs`): the
//! result lives as long as what it holds. `One` has no constructor, so this only
//! checks the signature.
use diplomat_feature_tests as _;
use diplomat_feature_tests_rust::{DiplomatBox, One, Two};

fn check<'h>(
    a: &'h One<'h>,
    b: &'h One<'h>,
    c: &'h Two<'h, 'h>,
    d: &'h Two<'h, 'h>,
    nohold: &Two<'_, '_>,
) -> DiplomatBox<One<'h>> {
    One::many_dependents(a, b, c, d, nohold)
}

fn main() {
    let _ = check;
}
