#[repr(C)]
pub struct OpaqueThinIter<'a> {
    // Lives in the library's memory, so it is only ever reached through `&`, `&mut`
    // or `DiplomatBox`. Not `Send`, `Sync` or `Unpin`: the library does not say
    // whether that would be safe.
    _private: [u8; 0],
    _marker: core::marker::PhantomData<(*mut u8, core::marker::PhantomPinned)>,
    _lifetimes: core::marker::PhantomData<crate::Invariant<'a>>,
}

impl<'a> OpaqueThinIter<'a> {
    pub fn next(&'a mut self) -> Option<&'a crate::OpaqueThin> {
        // Safety: Borrowed returns are null for `None`, and live as long as the signature says.
        unsafe { OpaqueThinIter_next(self).as_ref() }
    }
}

extern "C" {
    fn OpaqueThinIter_next<'a>(this: *mut OpaqueThinIter<'a>) -> *const crate::OpaqueThin;
}

// Safety: `OpaqueThinIter_destroy` frees a `Box<OpaqueThinIter>` returned by the library.
unsafe impl<'a> crate::DiplomatOpaque for OpaqueThinIter<'a> {
    unsafe fn destroy(ptr: *mut Self) {
        OpaqueThinIter_destroy(ptr)
    }
}

extern "C" {
    fn OpaqueThinIter_destroy(this: *mut OpaqueThinIter<'_>);
}