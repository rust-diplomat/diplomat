#[repr(C)]
pub struct Foo<'a> {
    // Lives in the library's memory, so it is only ever reached through `&`, `&mut`
    // or `DiplomatBox`. Not `Send`, `Sync` or `Unpin`: the library does not say
    // whether that would be safe.
    _private: [u8; 0],
    _marker: core::marker::PhantomData<(*mut u8, core::marker::PhantomPinned)>,
    _lifetimes: core::marker::PhantomData<&'a ()>,
}

impl Foo<'_> {
    pub fn new<'a>(x: &'a [u8]) -> crate::DiplomatBox<crate::Foo<'a>> {
        // Safety: `Box` returns are never null, and the caller owns them.
        unsafe { crate::DiplomatBox::from_raw(Foo_new(crate::DiplomatSlice::new(x))) }
    }
}

impl<'a> Foo<'a> {
    pub fn get_bar<'b>(&'b self) -> crate::DiplomatBox<crate::Bar<'b, 'a>> where 'a: 'b {
        // Safety: `Box` returns are never null, and the caller owns them.
        unsafe { crate::DiplomatBox::from_raw(Foo_get_bar(self)) }
    }
}

extern "C" {
    fn Foo_new<'a>(x: crate::DiplomatSlice<u8>) -> *mut crate::Foo<'a>;
    fn Foo_get_bar<'a, 'b>(this: *const Foo<'a>) -> *mut crate::Bar<'b, 'a>;
}

// Safety: `Foo_destroy` frees a `Box<Foo>` returned by the library.
unsafe impl<'a> crate::DiplomatOpaque for Foo<'a> {
    unsafe fn destroy(ptr: *mut Self) {
        Foo_destroy(ptr)
    }
}

extern "C" {
    fn Foo_destroy(this: *mut Foo<'_>);
}