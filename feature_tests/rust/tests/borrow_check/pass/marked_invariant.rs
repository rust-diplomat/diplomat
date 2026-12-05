//! The same opaque compiles once it is marked `#[diplomat::invariant]`.
#[diplomat::bridge]
mod ffi {
    #[diplomat::opaque]
    #[diplomat::invariant]
    pub struct Holder<'a>(core::cell::RefCell<&'a u8>);
}

fn main() {}
