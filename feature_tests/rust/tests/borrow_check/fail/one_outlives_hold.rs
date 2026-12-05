//! `One::transitivity` holds `hold`, so the result cannot outlive it.
use diplomat_feature_tests as _;
use diplomat_feature_tests_rust::{DiplomatBox, One};

fn transitivity<'h, 'n>(hold: &'h One<'h>, nohold: &'n One<'n>) -> DiplomatBox<One<'n>> {
    One::transitivity(hold, nohold)
}

fn main() {
    let _ = transitivity;
}
