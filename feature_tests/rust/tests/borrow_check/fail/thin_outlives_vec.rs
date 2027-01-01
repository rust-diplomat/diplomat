//! An element borrowed from an `OpaqueThinVec` cannot outlive the vec.
use diplomat_feature_tests as _;
use diplomat_feature_tests_rust::OpaqueThinVec;

fn main() {
    let vec = OpaqueThinVec::create(&[1], &[1.5], b"c");
    let first = vec.first().unwrap();
    drop(vec);
    let _ = first.a();
}
