//! `One::diamond_bottom` holds `bottom`, so the result cannot outlive it.
use diplomat_feature_tests as _;
use diplomat_feature_tests_rust::{DiplomatBox, One};

fn diamond_bottom<'t, 'b>(
    top: &One<'t>,
    left: &One<'_>,
    right: &One<'_>,
    bottom: &One<'b>,
) -> DiplomatBox<One<'t>> {
    One::diamond_bottom(top, left, right, bottom)
}

fn main() {
    let _ = diamond_bottom;
}
