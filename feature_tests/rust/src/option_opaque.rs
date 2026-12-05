#[repr(C)]
pub struct OptionOpaque {
    // Lives in the library's memory, so it is only ever reached through `&`, `&mut`
    // or `DiplomatBox`. Not `Send`, `Sync` or `Unpin`: the library does not say
    // whether that would be safe.
    _private: [u8; 0],
    _marker: core::marker::PhantomData<(*mut u8, core::marker::PhantomPinned)>,
}

impl OptionOpaque {
    pub fn new(i: i32) -> Option<crate::DiplomatBox<crate::OptionOpaque>> {
        // Safety: `Box` returns are null for `None`, and the caller owns them.
        unsafe { core::ptr::NonNull::new(OptionOpaque_new(i)).map(|ptr| crate::DiplomatBox::from_raw(ptr.as_ptr())) }
    }

    pub fn new_none() -> Option<crate::DiplomatBox<crate::OptionOpaque>> {
        // Safety: `Box` returns are null for `None`, and the caller owns them.
        unsafe { core::ptr::NonNull::new(OptionOpaque_new_none()).map(|ptr| crate::DiplomatBox::from_raw(ptr.as_ptr())) }
    }

    pub fn returns_none_self<'a>(&'a self) -> Option<&'a crate::OptionOpaque> {
        // Safety: Borrowed returns are null for `None`, and live as long as the signature says.
        unsafe { OptionOpaque_returns_none_self(self).as_ref() }
    }

    pub fn returns_some_self<'a>(&'a self) -> Option<&'a crate::OptionOpaque> {
        // Safety: Borrowed returns are null for `None`, and live as long as the signature says.
        unsafe { OptionOpaque_returns_some_self(self).as_ref() }
    }

    pub fn assert_integer(&self, i: i32) {
        unsafe { OptionOpaque_assert_integer(self, i) }
    }

    pub fn option_opaque_argument(arg: Option<&crate::OptionOpaque>) -> bool {
        unsafe { OptionOpaque_option_opaque_argument(arg.map_or(core::ptr::null(), |arg| arg as *const _)) }
    }
}

extern "C" {
    fn OptionOpaque_new(i: i32) -> *mut crate::OptionOpaque;
    fn OptionOpaque_new_none() -> *mut crate::OptionOpaque;
    fn OptionOpaque_returns_none_self(this: *const OptionOpaque) -> *const crate::OptionOpaque;
    fn OptionOpaque_returns_some_self(this: *const OptionOpaque) -> *const crate::OptionOpaque;
    fn OptionOpaque_assert_integer(this: *const OptionOpaque, i: i32);
    fn OptionOpaque_option_opaque_argument(arg: *const crate::OptionOpaque) -> bool;
}

// Safety: `OptionOpaque_destroy` frees a `Box<OptionOpaque>` returned by the library.
unsafe impl crate::DiplomatOpaque for OptionOpaque {
    unsafe fn destroy(ptr: *mut Self) {
        OptionOpaque_destroy(ptr)
    }
}

extern "C" {
    fn OptionOpaque_destroy(this: *mut OptionOpaque);
}