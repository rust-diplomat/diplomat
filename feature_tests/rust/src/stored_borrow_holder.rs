#[repr(C)]
pub struct StoredBorrowHolder<'a> {
    // Lives in the library's memory, so it is only ever reached through `&`, `&mut`
    // or `DiplomatBox`. Not `Send`, `Sync` or `Unpin`: the library does not say
    // whether that would be safe.
    _private: [u8; 0],
    _marker: core::marker::PhantomData<(*mut u8, core::marker::PhantomPinned)>,
    _lifetimes: core::marker::PhantomData<crate::Invariant<'a>>,
}

impl<'a> StoredBorrowHolder<'a> {
    pub fn store(&'a self, target: &'a crate::StoredBorrowTarget) {
        unsafe { StoredBorrowHolder_store(self, target) }
    }

    pub fn view<'b>(&'b self) -> &'b crate::StoredBorrowHolder<'a> where 'a: 'b {
        // Safety: Borrowed returns are never null, and live as long as the signature says.
        unsafe { &*StoredBorrowHolder_view(self) }
    }

    pub fn touch<'anon_0>(&'anon_0 mut self) {
        unsafe { StoredBorrowHolder_touch(self) }
    }
}

extern "C" {
    fn StoredBorrowHolder_store<'a>(this: *const StoredBorrowHolder<'a>, target: *const crate::StoredBorrowTarget);
    fn StoredBorrowHolder_view<'a>(this: *const StoredBorrowHolder<'a>) -> *const crate::StoredBorrowHolder<'a>;
    fn StoredBorrowHolder_touch<'a>(this: *mut StoredBorrowHolder<'a>);
}

// Safety: `StoredBorrowHolder_destroy` frees a `Box<StoredBorrowHolder>` returned by the library.
unsafe impl<'a> crate::DiplomatOpaque for StoredBorrowHolder<'a> {
    unsafe fn destroy(ptr: *mut Self) {
        StoredBorrowHolder_destroy(ptr)
    }
}

extern "C" {
    fn StoredBorrowHolder_destroy(this: *mut StoredBorrowHolder<'_>);
}