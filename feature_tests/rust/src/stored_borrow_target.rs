#[repr(C)]
pub struct StoredBorrowTarget {
    // Lives in the library's memory, so it is only ever reached through `&`, `&mut`
    // or `DiplomatBox`. Not `Send`, `Sync` or `Unpin`: the library does not say
    // whether that would be safe.
    _private: [u8; 0],
    _marker: core::marker::PhantomData<(*mut u8, core::marker::PhantomPinned)>,
}

impl StoredBorrowTarget {
    pub fn create() -> crate::DiplomatBox<crate::StoredBorrowTarget> {
        // Safety: `Box` returns are never null, and the caller owns them.
        unsafe { crate::DiplomatBox::from_raw(StoredBorrowTarget_create()) }
    }

    pub fn make_holder<'a>(&'a self) -> crate::DiplomatBox<crate::StoredBorrowHolder<'a>> {
        // Safety: `Box` returns are never null, and the caller owns them.
        unsafe { crate::DiplomatBox::from_raw(StoredBorrowTarget_make_holder(self)) }
    }

    pub fn touch(&mut self) {
        unsafe { StoredBorrowTarget_touch(self) }
    }

    pub fn reset_drop_count() {
        unsafe { StoredBorrowTarget_reset_drop_count() }
    }

    pub fn drop_count() -> u64 {
        unsafe { StoredBorrowTarget_drop_count() }
    }
}

extern "C" {
    fn StoredBorrowTarget_create() -> *mut crate::StoredBorrowTarget;
    fn StoredBorrowTarget_make_holder<'a>(this: *const StoredBorrowTarget) -> *mut crate::StoredBorrowHolder<'a>;
    fn StoredBorrowTarget_touch(this: *mut StoredBorrowTarget);
    fn StoredBorrowTarget_reset_drop_count();
    fn StoredBorrowTarget_drop_count() -> u64;
}

// Safety: `StoredBorrowTarget_destroy` frees a `Box<StoredBorrowTarget>` returned by the library.
unsafe impl crate::DiplomatOpaque for StoredBorrowTarget {
    unsafe fn destroy(ptr: *mut Self) {
        StoredBorrowTarget_destroy(ptr)
    }
}

extern "C" {
    fn StoredBorrowTarget_destroy(this: *mut StoredBorrowTarget);
}