#[diplomat::bridge]
pub mod ffi {
    pub enum UnimportedEnum {
        A,
        B,
        C,
    }

    pub struct ImportedStruct {
        foo: UnimportedEnum,
        count: u8,
    }
    
    #[diplomat::attr(not(supports=imports), disable)]
    pub fn test_import(t : diplomat_feature_tests_import::ffi::TestStruct, x : i32) {
        assert_eq!(t.x, x)
    }

    use diplomat_feature_tests_import::ffi::{TestOpaque, TestEnum};
    
    #[diplomat::attr(not(supports=imports), disable)]
    pub fn test_opaque_import(t : &TestOpaque, z : i32) {
        assert_eq!(t.z, z)
    }
    
    #[diplomat::attr(not(supports=imports), disable)]
    pub fn test_enum_import(t : TestEnum, i : i32) {
        assert_eq!(t as i32, i)
    }
}
