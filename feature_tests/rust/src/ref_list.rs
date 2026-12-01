#[repr(C)]
pub struct RefList<'a> {
    // Lives in the library's memory, so it is only ever reached through `&`, `&mut`
    // or `DiplomatBox`. Not `Send`, `Sync` or `Unpin`: the library does not say
    // whether that would be safe.
    _private: [u8; 0],
    _marker: core::marker::PhantomData<(*mut u8, core::marker::PhantomPinned)>,
    _lifetimes: core::marker::PhantomData<crate::Invariant<'a>>,
}

impl RefList<'_> {
    pub fn node<'b>(data: &'b crate::RefListParameter) -> crate::DiplomatBox<crate::RefList<'b>> {
        // Safety: `Box` returns are never null, and the caller owns them.
        unsafe { crate::DiplomatBox::from_raw(RefList_node(data)) }
    }
}

extern "C" {
    fn RefList_node<'b>(data: *const crate::RefListParameter) -> *mut crate::RefList<'b>;
}

// Safety: `RefList_destroy` frees a `Box<RefList>` returned by the library.
unsafe impl<'a> crate::DiplomatOpaque for RefList<'a> {
    unsafe fn destroy(ptr: *mut Self) {
        RefList_destroy(ptr)
    }
}

extern "C" {
    fn RefList_destroy(this: *mut RefList<'_>);
}