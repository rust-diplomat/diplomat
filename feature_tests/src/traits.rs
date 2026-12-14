#[diplomat::bridge]
mod ffi {
    use crate::callbacks::ffi::FFIError;

    #[diplomat::cfg(supports = "traits")]
    pub struct TraitTestingStruct {
        x: i32,
        y: i32,
    }

    #[diplomat::cfg(all(
        supports = "traits",
        not(supports = "callback_returns_must_be_fallible")
    ))]
    pub trait TesterTrait {
        fn test_trait_fn(&self, x: u32) -> u32;
        fn test_void_trait_fn(&self);
        fn test_struct_trait_fn(&self, s: TraitTestingStruct) -> i32;
        #[diplomat::attr(kotlin, disable)]
        fn test_result_output(&self) -> Result<u32, ()>;
        #[diplomat::attr(kotlin, disable)]
        fn test_optional_output(&self, x: u32) -> Option<u32>;
        #[diplomat::attr(kotlin, disable)]
        fn test_result_of_optional(&self, is_ok: bool) -> Result<u32, DiplomatOption<u32>>;
    }

    #[diplomat::cfg(supports = "traits")]
    #[diplomat::attr(supports = "callback_returns_must_be_fallible", disable)]
    pub struct TraitWrapper {
        cant_be_empty: bool,
    }

    impl TraitWrapper {
        pub fn test_with_trait(t: impl TesterTrait, x: i32) -> i32 {
            t.test_void_trait_fn();
            t.test_trait_fn(x.try_into().unwrap()).try_into().unwrap()
        }

        pub fn test_trait_with_struct(t: impl TesterTrait) -> i32 {
            let arg = TraitTestingStruct { x: 1, y: 5 };
            t.test_struct_trait_fn(arg)
        }

        #[diplomat::attr(kotlin, disable)]
        pub fn test_result_output(t: impl TesterTrait) {
            assert_eq!(t.test_result_output(), Ok(0));
        }

        #[diplomat::attr(kotlin, disable)]
        pub fn test_optional_output(t: impl TesterTrait, x: u32) {
            assert_eq!(t.test_optional_output(x), Some(5));
        }

        #[diplomat::attr(kotlin, disable)]
        pub fn test_result_of_optional(
            t: impl TesterTrait,
            is_ok: bool,
        ) -> Result<u32, DiplomatOption<u32>> {
            t.test_result_of_optional(is_ok)
        }
    }

    #[diplomat::cfg(all(supports = "traits", supports = "callback_returns_must_be_fallible"))]
    pub trait FallibleTesterTrait {
        fn test_void_trait_fn(&self) -> Result<(), FFIError>;
        fn test_result_output(&self, x: u32) -> Result<u32, FFIError>;
    }

    #[diplomat::cfg(all(supports = "traits", supports = "callback_returns_must_be_fallible"))]
    pub struct FallibleTraitWrapper {
        cant_be_empty: bool,
    }

    impl FallibleTraitWrapper {
        pub fn test_with_trait(t: impl FallibleTesterTrait) {
            let _ = t.test_void_trait_fn();
        }

        pub fn test_result_output(t: impl FallibleTesterTrait, x: u32) -> Result<u32, FFIError> {
            t.test_result_output(x)
        }
    }

    #[diplomat::attr(not(dotnet), disable)]
    pub struct TraitEnumStruct {
        flag: bool,
        err: FFIError,
    }

    #[diplomat::attr(not(dotnet), disable)]
    pub trait DotnetBasicTrait {
        fn on_enum_and_struct(
            &self,
            flag: bool,
            e: FFIError,
            s: TraitEnumStruct,
        ) -> Result<TraitEnumStruct, FFIError>;
        fn on_enum_return(&self) -> Result<FFIError, FFIError>;
    }

    #[diplomat::attr(not(dotnet), disable)]
    pub trait StoredDotnetTrait {
        fn notify(&self) -> Result<(), FFIError>;
        fn compute(&self, x: i32) -> Result<i32, FFIError>;
    }

    #[diplomat::attr(not(dotnet), disable)]
    pub trait DotnetSliceTrait {
        fn on_slices(
            &self,
            u8s: &[u8],
            u16s: &[u16],
            u32s: &[u32],
            text: &str,
            raw_utf8: &diplomat_runtime::DiplomatUnvalidatedUtf8,
            raw_utf16: &diplomat_runtime::DiplomatUnvalidatedUtf16,
        ) -> Result<bool, FFIError>;
        fn on_void_span(&self, text: &str, bytes: &[u8]) -> Result<(), FFIError>;
    }

    #[diplomat::attr(not(dotnet), disable)]
    #[diplomat::opaque]
    pub struct StoredTraitHolder {
        held: Box<dyn StoredDotnetTrait>,
    }

    impl StoredTraitHolder {
        #[diplomat::attr(auto, constructor)]
        pub fn new(t: impl StoredDotnetTrait + 'static) -> Box<Self> {
            Box::new(Self { held: Box::new(t) })
        }

        pub fn call_compute(&self, x: i32) -> Result<i32, FFIError> {
            self.held.compute(x)
        }
    }

    #[diplomat::attr(not(dotnet), disable)]
    pub struct DotnetTraitRunner {
        cant_be_empty: bool,
    }

    impl DotnetTraitRunner {
        pub fn run_enum_and_struct(
            t: impl DotnetBasicTrait,
            flag: bool,
        ) -> Result<TraitEnumStruct, FFIError> {
            let s = TraitEnumStruct {
                flag,
                err: FFIError::User,
            };
            t.on_enum_and_struct(flag, FFIError::User, s)
        }

        pub fn run_enum_return(t: impl DotnetBasicTrait) -> Result<FFIError, FFIError> {
            t.on_enum_return()
        }

        pub fn run_two_traits(
            a: impl StoredDotnetTrait,
            b: impl StoredDotnetTrait,
            x: i32,
        ) -> Result<i32, FFIError> {
            a.notify()?;
            b.notify()?;
            Ok(a.compute(x)? + b.compute(x)?)
        }

        pub fn write_with_trait(
            t: impl StoredDotnetTrait,
            x: i32,
            w: &mut DiplomatWrite,
        ) -> Result<(), FFIError> {
            use std::fmt::Write;
            let v = t.compute(x)?;
            let _ = write!(w, "trait={v}");
            Ok(())
        }

        pub fn run_slices_trait(t: impl DotnetSliceTrait, empty: bool) -> Result<bool, FFIError> {
            if empty {
                t.on_void_span("", &[])?;
                t.on_slices(&[], &[], &[], "", b"", &[])
            } else {
                let utf16: Vec<u16> = "hi😀".encode_utf16().collect();
                t.on_void_span("hello", &[9, 8, 7])?;
                t.on_slices(
                    &[1, 2, 255],
                    &[10, 65535],
                    &[100, 0xDEAD_BEEF],
                    "你好😀",
                    b"\xff\x00raw",
                    &utf16,
                )
            }
        }
    }
}
