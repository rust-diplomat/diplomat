#[repr(C)]
pub struct Bar<'b, 'a> {
    // Lives in the library's memory, so it is only ever reached through `&`, `&mut`
    // or `DiplomatBox`. Not `Send`, `Sync` or `Unpin`: the library does not say
    // whether that would be safe.
    _private: [u8; 0],
    _marker: core::marker::PhantomData<(*mut u8, core::marker::PhantomPinned)>,
    _lifetimes: core::marker::PhantomData<(&'b (), &'a ())>,
}

impl<'b, 'a> Bar<'b, 'a> {
    pub fn foo(&'b self) -> &'b crate::Foo<'a> where 'a: 'b {
        // Safety: Borrowed returns are never null, and live as long as the signature says.
        unsafe { &*Bar_foo(self) }
    }
}

extern "C" {
    fn Bar_foo<'b, 'a>(this: *const Bar<'b, 'a>) -> *const crate::Foo<'a>;
}

// Safety: `Bar_destroy` frees a `Box<Bar>` returned by the library.
unsafe impl<'b, 'a> crate::DiplomatOpaque for Bar<'b, 'a> {
    unsafe fn destroy(ptr: *mut Self) {
        Bar_destroy(ptr)
    }
}

extern "C" {
    fn Bar_destroy(this: *mut Bar<'_, '_>);
}