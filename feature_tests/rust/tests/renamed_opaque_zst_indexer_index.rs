//! `RenamedOpaqueZSTIndexer::index` returns `Option<DiplomatBox<_>>` of a zero-sized
//! opaque: `Some` up to index 2.

// Links in the `extern "C"` functions that the bindings call.
use diplomat_feature_tests as _;

use diplomat_feature_tests_rust::RenamedOpaqueZSTIndexer;

#[test]
fn index() {
    let indexer = RenamedOpaqueZSTIndexer::new();
    for i in 0..=2 {
        assert!(indexer.index(i).is_some(), "index {i}");
    }
    assert!(indexer.index(3).is_none());
}
