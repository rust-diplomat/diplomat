#[repr(C)]
pub struct OptionString {
    // Lives in the library's memory, so it is only ever reached through `&`, `&mut`
    // or `DiplomatBox`. Not `Send`, `Sync` or `Unpin`: the library does not say
    // whether that would be safe.
    _private: [u8; 0],
    _marker: core::marker::PhantomData<(*mut u8, core::marker::PhantomPinned)>,
}

impl OptionString {
    pub fn new(diplomat_str: &[u8]) -> Option<crate::DiplomatBox<crate::OptionString>> {
        // Safety: `Box` returns are null for `None`, and the caller owns them.
        unsafe { core::ptr::NonNull::new(OptionString_new(crate::DiplomatSlice::new(diplomat_str))).map(|ptr| crate::DiplomatBox::from_raw(ptr.as_ptr())) }
    }
}

extern "C" {
    fn OptionString_new(diplomat_str: crate::DiplomatSlice<u8>) -> *mut crate::OptionString;
}

// Safety: `OptionString_destroy` frees a `Box<OptionString>` returned by the library.
unsafe impl crate::DiplomatOpaque for OptionString {
    unsafe fn destroy(ptr: *mut Self) {
        OptionString_destroy(ptr)
    }
}

extern "C" {
    fn OptionString_destroy(this: *mut OptionString);
}