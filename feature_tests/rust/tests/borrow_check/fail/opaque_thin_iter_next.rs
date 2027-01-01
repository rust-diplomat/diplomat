//! Known limitation: `OpaqueThinIter::next(&'a mut self)` cannot be called on an
//! owned `OpaqueThinIter<'a>`. It borrows the iterator for all of `'a`, and the
//! `Drop` of `DiplomatBox` needs `'a` to still be alive when it runs.
use diplomat_feature_tests as _;
use diplomat_feature_tests_rust::OpaqueThinVec;

fn main() {
    let vec = OpaqueThinVec::create(&[1], &[1.5], b"c");
    let mut iter = vec.iter();
    let _ = iter.next();
}
