#[repr(C)]
pub struct One<'a> {
    // Lives in the library's memory, so it is only ever reached through `&`, `&mut`
    // or `DiplomatBox`. Not `Send`, `Sync` or `Unpin`: the library does not say
    // whether that would be safe.
    _private: [u8; 0],
    _marker: core::marker::PhantomData<(*mut u8, core::marker::PhantomPinned)>,
    _lifetimes: core::marker::PhantomData<crate::Invariant<'a>>,
}

impl One<'_> {
    pub fn transitivity<'a, 'e, 'x, 'anon_0>(hold: &'x crate::One<'e>, nohold: &'anon_0 crate::One<'x>) -> crate::DiplomatBox<crate::One<'a>> where 'e: 'a, 'e: 'x {
        // Safety: `Box` returns are never null, and the caller owns them.
        unsafe { crate::DiplomatBox::from_raw(One_transitivity(hold, nohold)) }
    }

    pub fn cycle<'a, 'b, 'x, 'anon_0>(hold: &'anon_0 crate::Two<'x, 'b>, nohold: &'x crate::One<'x>) -> crate::DiplomatBox<crate::One<'a>> where 'b: 'a, 'a: 'b {
        // Safety: `Box` returns are never null, and the caller owns them.
        unsafe { crate::DiplomatBox::from_raw(One_cycle(hold, nohold)) }
    }

    pub fn many_dependents<'a, 'b, 'c, 'd, 'x, 'y, 'anon_0>(a: &'x crate::One<'a>, b: &'b crate::One<'a>, c: &'anon_0 crate::Two<'x, 'c>, d: &'x crate::Two<'d, 'y>, nohold: &'x crate::Two<'x, 'y>) -> crate::DiplomatBox<crate::One<'a>> where 'c: 'a, 'b: 'a, 'd: 'a, 'a: 'b, 'c: 'b, 'd: 'b, 'y: 'x, 'a: 'x, 'c: 'x, 'b: 'x, 'd: 'x {
        // Safety: `Box` returns are never null, and the caller owns them.
        unsafe { crate::DiplomatBox::from_raw(One_many_dependents(a, b, c, d, nohold)) }
    }

    pub fn return_outlives_param<'short, 'long, 'anon_0>(hold: &'anon_0 crate::Two<'long, 'short>, nohold: &'short crate::One<'short>) -> crate::DiplomatBox<crate::One<'long>> where 'long: 'short {
        // Safety: `Box` returns are never null, and the caller owns them.
        unsafe { crate::DiplomatBox::from_raw(One_return_outlives_param(hold, nohold)) }
    }

    pub fn diamond_top<'top, 'left, 'right, 'bottom, 'anon_0, 'anon_1, 'anon_2, 'anon_3>(top: &'anon_0 crate::One<'top>, left: &'anon_1 crate::One<'left>, right: &'anon_2 crate::One<'right>, bottom: &'anon_3 crate::One<'bottom>) -> crate::DiplomatBox<crate::One<'top>> where 'right: 'top, 'bottom: 'top, 'left: 'top, 'bottom: 'left, 'bottom: 'right {
        // Safety: `Box` returns are never null, and the caller owns them.
        unsafe { crate::DiplomatBox::from_raw(One_diamond_top(top, left, right, bottom)) }
    }

    pub fn diamond_left<'top, 'left, 'right, 'bottom, 'anon_0, 'anon_1, 'anon_2, 'anon_3>(top: &'anon_0 crate::One<'top>, left: &'anon_1 crate::One<'left>, right: &'anon_2 crate::One<'right>, bottom: &'anon_3 crate::One<'bottom>) -> crate::DiplomatBox<crate::One<'left>> where 'right: 'top, 'bottom: 'top, 'left: 'top, 'bottom: 'left, 'bottom: 'right {
        // Safety: `Box` returns are never null, and the caller owns them.
        unsafe { crate::DiplomatBox::from_raw(One_diamond_left(top, left, right, bottom)) }
    }

    pub fn diamond_right<'top, 'left, 'right, 'bottom, 'anon_0, 'anon_1, 'anon_2, 'anon_3>(top: &'anon_0 crate::One<'top>, left: &'anon_1 crate::One<'left>, right: &'anon_2 crate::One<'right>, bottom: &'anon_3 crate::One<'bottom>) -> crate::DiplomatBox<crate::One<'right>> where 'right: 'top, 'bottom: 'top, 'left: 'top, 'bottom: 'left, 'bottom: 'right {
        // Safety: `Box` returns are never null, and the caller owns them.
        unsafe { crate::DiplomatBox::from_raw(One_diamond_right(top, left, right, bottom)) }
    }

    pub fn diamond_bottom<'top, 'left, 'right, 'bottom, 'anon_0, 'anon_1, 'anon_2, 'anon_3>(top: &'anon_0 crate::One<'top>, left: &'anon_1 crate::One<'left>, right: &'anon_2 crate::One<'right>, bottom: &'anon_3 crate::One<'bottom>) -> crate::DiplomatBox<crate::One<'bottom>> where 'right: 'top, 'bottom: 'top, 'left: 'top, 'bottom: 'left, 'bottom: 'right {
        // Safety: `Box` returns are never null, and the caller owns them.
        unsafe { crate::DiplomatBox::from_raw(One_diamond_bottom(top, left, right, bottom)) }
    }

    pub fn diamond_and_nested_types<'a, 'b, 'c, 'd, 'x, 'y, 'anon_0, 'anon_1, 'anon_2, 'anon_3>(a: &'anon_0 crate::One<'a>, b: &'y crate::One<'b>, c: &'anon_1 crate::One<'c>, d: &'anon_2 crate::One<'d>, nohold: &'anon_3 crate::One<'x>) -> crate::DiplomatBox<crate::One<'a>> where 'b: 'a, 'd: 'a, 'c: 'a, 'd: 'b, 'c: 'b, 'd: 'c, 'b: 'y, 'd: 'y, 'c: 'y {
        // Safety: `Box` returns are never null, and the caller owns them.
        unsafe { crate::DiplomatBox::from_raw(One_diamond_and_nested_types(a, b, c, d, nohold)) }
    }

    pub fn implicit_bounds<'a, 'd, 'x, 'y, 'anon_0, 'anon_1>(explicit_hold: &'d crate::One<'x>, implicit_hold: &'anon_0 crate::One<'x>, nohold: &'anon_1 crate::One<'y>) -> crate::DiplomatBox<crate::One<'a>> where 'd: 'a, 'x: 'a, 'x: 'd {
        // Safety: `Box` returns are never null, and the caller owns them.
        unsafe { crate::DiplomatBox::from_raw(One_implicit_bounds(explicit_hold, implicit_hold, nohold)) }
    }

    pub fn implicit_bounds_deep<'a, 'b, 'c, 'd, 'x>(explicit_: &'a crate::One<'b>, implicit_1: &'b crate::One<'c>, implicit_2: &'c crate::One<'d>, nohold: &'x crate::One<'x>) -> crate::DiplomatBox<crate::One<'a>> where 'b: 'a, 'c: 'a, 'd: 'a, 'c: 'b, 'd: 'b, 'd: 'c {
        // Safety: `Box` returns are never null, and the caller owns them.
        unsafe { crate::DiplomatBox::from_raw(One_implicit_bounds_deep(explicit_, implicit_1, implicit_2, nohold)) }
    }
}

extern "C" {
    fn One_transitivity<'a, 'e, 'x>(hold: *const crate::One<'e>, nohold: *const crate::One<'x>) -> *mut crate::One<'a>;
    fn One_cycle<'a, 'b, 'x>(hold: *const crate::Two<'x, 'b>, nohold: *const crate::One<'x>) -> *mut crate::One<'a>;
    fn One_many_dependents<'a, 'c, 'd, 'x, 'y>(a: *const crate::One<'a>, b: *const crate::One<'a>, c: *const crate::Two<'x, 'c>, d: *const crate::Two<'d, 'y>, nohold: *const crate::Two<'x, 'y>) -> *mut crate::One<'a>;
    fn One_return_outlives_param<'short, 'long>(hold: *const crate::Two<'long, 'short>, nohold: *const crate::One<'short>) -> *mut crate::One<'long>;
    fn One_diamond_top<'top, 'left, 'right, 'bottom>(top: *const crate::One<'top>, left: *const crate::One<'left>, right: *const crate::One<'right>, bottom: *const crate::One<'bottom>) -> *mut crate::One<'top>;
    fn One_diamond_left<'top, 'left, 'right, 'bottom>(top: *const crate::One<'top>, left: *const crate::One<'left>, right: *const crate::One<'right>, bottom: *const crate::One<'bottom>) -> *mut crate::One<'left>;
    fn One_diamond_right<'top, 'left, 'right, 'bottom>(top: *const crate::One<'top>, left: *const crate::One<'left>, right: *const crate::One<'right>, bottom: *const crate::One<'bottom>) -> *mut crate::One<'right>;
    fn One_diamond_bottom<'top, 'left, 'right, 'bottom>(top: *const crate::One<'top>, left: *const crate::One<'left>, right: *const crate::One<'right>, bottom: *const crate::One<'bottom>) -> *mut crate::One<'bottom>;
    fn One_diamond_and_nested_types<'a, 'b, 'c, 'd, 'x>(a: *const crate::One<'a>, b: *const crate::One<'b>, c: *const crate::One<'c>, d: *const crate::One<'d>, nohold: *const crate::One<'x>) -> *mut crate::One<'a>;
    fn One_implicit_bounds<'a, 'x, 'y>(explicit_hold: *const crate::One<'x>, implicit_hold: *const crate::One<'x>, nohold: *const crate::One<'y>) -> *mut crate::One<'a>;
    fn One_implicit_bounds_deep<'a, 'b, 'c, 'd, 'x>(explicit_: *const crate::One<'b>, implicit_1: *const crate::One<'c>, implicit_2: *const crate::One<'d>, nohold: *const crate::One<'x>) -> *mut crate::One<'a>;
}

// Safety: `One_destroy` frees a `Box<One>` returned by the library.
unsafe impl<'a> crate::DiplomatOpaque for One<'a> {
    unsafe fn destroy(ptr: *mut Self) {
        One_destroy(ptr)
    }
}

extern "C" {
    fn One_destroy(this: *mut One<'_>);
}