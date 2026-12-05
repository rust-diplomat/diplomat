//! An opaque whose lifetime cannot be shortened must be marked
//! `#[diplomat::invariant]`, or the library itself fails to compile.
#[diplomat::bridge]
mod ffi {
    #[diplomat::opaque]
    pub struct Holder<'a>(core::cell::RefCell<&'a u8>);
}

fn main() {}
