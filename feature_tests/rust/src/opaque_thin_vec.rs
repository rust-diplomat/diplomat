#[repr(C)]
pub struct OpaqueThinVec {
    // Lives in the library's memory, so it is only ever reached through `&`, `&mut`
    // or `DiplomatBox`. Not `Send`, `Sync` or `Unpin`: the library does not say
    // whether that would be safe.
    _private: [u8; 0],
    _marker: core::marker::PhantomData<(*mut u8, core::marker::PhantomPinned)>,
}

impl OpaqueThinVec {
    pub fn create(a: &[i32], b: &[f32], c: &[u8]) -> crate::DiplomatBox<crate::OpaqueThinVec> {
        // Safety: `Box` returns are never null, and the caller owns them.
        unsafe { crate::DiplomatBox::from_raw(OpaqueThinVec_create(crate::DiplomatSlice::new(a), crate::DiplomatSlice::new(b), crate::DiplomatSlice::new(c))) }
    }

    pub fn iter<'a>(&'a self) -> crate::DiplomatBox<crate::OpaqueThinIter<'a>> {
        // Safety: `Box` returns are never null, and the caller owns them.
        unsafe { crate::DiplomatBox::from_raw(OpaqueThinVec_iter(self)) }
    }

    pub fn len(&self) -> usize {
        unsafe { OpaqueThinVec_len(self) }
    }

    pub fn get<'a>(&'a self, idx: usize) -> Option<&'a crate::OpaqueThin> {
        // Safety: Borrowed returns are null for `None`, and live as long as the signature says.
        unsafe { OpaqueThinVec_get(self, idx).as_ref() }
    }

    pub fn first<'a>(&'a self) -> Option<&'a crate::OpaqueThin> {
        // Safety: Borrowed returns are null for `None`, and live as long as the signature says.
        unsafe { OpaqueThinVec_first(self).as_ref() }
    }
}

extern "C" {
    fn OpaqueThinVec_create(a: crate::DiplomatSlice<i32>, b: crate::DiplomatSlice<f32>, c: crate::DiplomatSlice<u8>) -> *mut crate::OpaqueThinVec;
    fn OpaqueThinVec_iter<'a>(this: *const OpaqueThinVec) -> *mut crate::OpaqueThinIter<'a>;
    fn OpaqueThinVec_len(this: *const OpaqueThinVec) -> usize;
    fn OpaqueThinVec_get(this: *const OpaqueThinVec, idx: usize) -> *const crate::OpaqueThin;
    fn OpaqueThinVec_first(this: *const OpaqueThinVec) -> *const crate::OpaqueThin;
}

// Safety: `OpaqueThinVec_destroy` frees a `Box<OpaqueThinVec>` returned by the library.
unsafe impl crate::DiplomatOpaque for OpaqueThinVec {
    unsafe fn destroy(ptr: *mut Self) {
        OpaqueThinVec_destroy(ptr)
    }
}

extern "C" {
    fn OpaqueThinVec_destroy(this: *mut OpaqueThinVec);
}