#[diplomat::bridge]
pub mod ffi {
    pub struct TestStruct {
        pub x : i32,
        pub y: i32,
    }

    #[diplomat::opaque]
    pub struct TestOpaque {
        pub z : i32,
    }

    // Deliberately named the same as another type to test C ABI differentiation
    impl TestOpaque {
        pub fn new(z : i32) -> Box<Self> {
            Box::new(Self {
                z
            })
        }
    }

    pub enum TestEnum {
        One = 1,
        Two = 2,
        Three = 3
    }

    // Importing traits is currently unsupported.
    pub trait ImportedTrait {
        fn return_i32(&self) -> i32;
    }
}