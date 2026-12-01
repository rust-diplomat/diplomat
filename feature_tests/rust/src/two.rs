#[repr(C)]
pub struct Two<'a, 'b> {
    // Lives in the library's memory, so it is only ever reached through `&`, `&mut`
    // or `DiplomatBox`. Not `Send`, `Sync` or `Unpin`: the library does not say
    // whether that would be safe.
    _private: [u8; 0],
    _marker: core::marker::PhantomData<(*mut u8, core::marker::PhantomPinned)>,
    _lifetimes: core::marker::PhantomData<(crate::Invariant<'a>, crate::Invariant<'b>)>,
}

// Safety: `Two_destroy` frees a `Box<Two>` returned by the library.
unsafe impl<'a, 'b> crate::DiplomatOpaque for Two<'a, 'b> {
    unsafe fn destroy(ptr: *mut Self) {
        Two_destroy(ptr)
    }
}

extern "C" {
    fn Two_destroy(this: *mut Two<'_, '_>);
}