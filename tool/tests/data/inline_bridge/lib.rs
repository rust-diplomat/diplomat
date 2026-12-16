#[diplomat::bridge]
pub mod ffi {
    #[diplomat::opaque]
    pub struct Foo;

    impl Foo {
        pub fn name(&self) -> String {
            String::new()
        }
    }
}
