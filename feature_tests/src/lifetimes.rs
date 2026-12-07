struct DropRecord {
    drops: &'static std::sync::atomic::AtomicU64,
    checksum: Option<(&'static std::sync::atomic::AtomicU64, u64)>,
}

impl DropRecord {
    fn counted(drops: &'static std::sync::atomic::AtomicU64) -> Self {
        Self {
            drops,
            checksum: None,
        }
    }

    fn checksummed(
        drops: &'static std::sync::atomic::AtomicU64,
        checksum: &'static std::sync::atomic::AtomicU64,
        value: u64,
    ) -> Self {
        Self {
            drops,
            checksum: Some((checksum, value)),
        }
    }
}

impl Drop for DropRecord {
    fn drop(&mut self) {
        self.drops.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        if let Some((checksum, value)) = self.checksum {
            checksum.store(value, std::sync::atomic::Ordering::SeqCst);
        }
    }
}

#[diplomat::bridge]
pub mod ffi {
    use std::fmt::Write;

    use diplomat_runtime::DiplomatUnvalidatedUtf16;

    #[diplomat::opaque]
    pub struct Foo<'a>(&'a DiplomatUnvalidatedUtf8);

    #[diplomat::opaque]
    #[diplomat::transparent_convert]
    pub struct Bar<'b, 'a: 'b>(&'b Foo<'a>);

    #[diplomat::attr(dotnet, disable)]
    #[diplomat::attr(rust, disable)]
    pub struct BorrowedFields<'a> {
        a: DiplomatUnvalidatedUtf16Slice<'a>,
        b: DiplomatUnvalidatedUtf8Slice<'a>,
        c: DiplomatValidUtf8Slice<'a>,
    }

    #[diplomat::attr(dotnet, disable)]
    #[diplomat::attr(rust, disable)]
    pub struct BorrowedFieldsWithBounds<'a, 'b: 'a, 'c: 'b> {
        field_a: DiplomatUnvalidatedUtf16Slice<'a>,
        field_b: DiplomatUnvalidatedUtf8Slice<'b>,
        field_c: DiplomatValidUtf8Slice<'c>,
    }

    #[diplomat::attr(dotnet, disable)]
    #[diplomat::attr(rust, disable)]
    pub struct BorrowedFieldsReturning<'a> {
        bytes: DiplomatUnvalidatedUtf8Slice<'a>,
    }
    impl<'a> Foo<'a> {
        #[diplomat::attr(auto, constructor)]
        #[diplomat::attr(dotnet, disable)]
        pub fn new(x: &'a DiplomatUnvalidatedUtf8) -> Box<Self> {
            Box::new(Foo(x))
        }

        #[diplomat::cfg(supports = option)]
        #[diplomat::attr(dotnet, disable)]
        pub fn new_opt(x: Option<&'a DiplomatUnvalidatedUtf8>) -> Option<Box<Self>> {
            x.map(|x| Box::new(Foo(x)))
        }

        #[diplomat::attr(auto, getter = "bar")]
        pub fn get_bar<'b>(&'b self) -> Box<Bar<'b, 'a>> {
            Box::new(Bar(self))
        }

        #[diplomat::attr(auto, named_constructor = "static")]
        #[diplomat::cfg(supports = static_slices)]
        pub fn new_static(x: &'static DiplomatUnvalidatedUtf8) -> Box<Self> {
            Box::new(Foo(x))
        }

        #[diplomat::attr(dotnet, disable)]
        #[diplomat::attr(rust, disable)]
        pub fn as_returning(&self) -> BorrowedFieldsReturning<'a> {
            BorrowedFieldsReturning {
                bytes: self.0.into(),
            }
        }

        #[diplomat::attr(auto, named_constructor)]
        #[diplomat::attr(dotnet, disable)]
        pub fn extract_from_fields(fields: BorrowedFields<'a>) -> Box<Self> {
            Box::new(Foo(fields.b.into()))
        }

        // Don't yet support borrowing from slices
        #[diplomat::attr(auto, named_constructor)]
        #[diplomat::attr(dotnet, disable)]
        /// Test that the extraction logic correctly pins the right fields
        pub fn extract_from_bounds<'x, 'y: 'x + 'a, 'z: 'x + 'y>(
            bounds: BorrowedFieldsWithBounds<'x, 'y, 'z>,
            another_string: &'a DiplomatUnvalidatedUtf8,
        ) -> Box<Self> {
            if bounds.field_b.is_empty() {
                Box::new(Self(another_string))
            } else {
                Box::new(Self(bounds.field_b.into()))
            }
        }
    }

    impl<'x> BorrowedFields<'x> {
        pub fn from_bar_and_strings(
            bar: &'x Bar<'x, 'x>,
            dstr16: &'x DiplomatUnvalidatedUtf16,
            utf8_str: &'x str,
        ) -> Self {
            BorrowedFields {
                a: dstr16.into(),
                b: bar.0 .0.into(),
                c: utf8_str.into(),
            }
        }
    }

    impl<'x, 'y: 'x, 'z: 'y> BorrowedFieldsWithBounds<'x, 'y, 'z> {
        pub fn from_foo_and_strings(
            foo: &'x Foo<'y>,
            dstr16_x: &'x DiplomatUnvalidatedUtf16,
            utf8_str_z: &'z str,
        ) -> Self {
            BorrowedFieldsWithBounds {
                field_a: dstr16_x.into(),
                field_b: foo.0.into(),
                field_c: utf8_str_z.into(),
            }
        }
    }

    #[diplomat::attr(dotnet, disable)]
    #[diplomat::attr(rust, disable)]
    pub struct NestedBorrowedFields<'x, 'y: 'x, 'z> {
        fields: BorrowedFields<'x>,
        bounds: BorrowedFieldsWithBounds<'x, 'y, 'y>,
        bounds2: BorrowedFieldsWithBounds<'z, 'z, 'z>,
    }

    impl<'x, 'y: 'x, 'z> NestedBorrowedFields<'x, 'y, 'z> {
        pub fn from_bar_and_foo_and_strings(
            bar: &'x Bar<'x, 'y>,
            foo: &'z Foo<'z>,
            dstr16_x: &'x DiplomatUnvalidatedUtf16,
            dstr16_z: &'z DiplomatUnvalidatedUtf16,
            utf8_str_y: &'y str,
            utf8_str_z: &'z str,
        ) -> Self {
            let fields = BorrowedFields::from_bar_and_strings(bar, dstr16_x, utf8_str_y);
            let bounds =
                BorrowedFieldsWithBounds::from_foo_and_strings(bar.0, dstr16_x, utf8_str_y);
            let bounds2 = BorrowedFieldsWithBounds::from_foo_and_strings(foo, dstr16_z, utf8_str_z);
            Self {
                fields,
                bounds,
                bounds2,
            }
        }
    }

    // FIXME(#191): This test breaks the C++ codegen
    impl<'b, 'a: 'b> Bar<'b, 'a> {
        #[diplomat::attr(auto, getter)]
        pub fn foo(&'b self) -> &'b Foo<'a> {
            self.0
        }
    }

    #[derive(Copy, Clone)]
    #[diplomat::opaque]
    pub struct One<'a>(super::One<'a>);

    #[derive(Copy, Clone)]
    #[diplomat::opaque]
    pub struct Two<'a, 'b>(super::Two<'a, 'b>);

    impl<'o> One<'o> {
        // Holds: [hold]
        #[allow(clippy::extra_unused_lifetimes)]
        #[diplomat::attr(auto, named_constructor)]
        #[diplomat::attr(dotnet, disable)]
        pub fn transitivity<'a, 'b: 'a, 'c: 'b, 'd: 'c, 'e: 'd, 'x>(
            hold: &'x One<'e>,
            nohold: &One<'x>,
        ) -> Box<One<'a>> {
            let _ = (hold, nohold);
            unimplemented!()
        }

        // Holds: [hold]
        #[allow(clippy::extra_unused_lifetimes)]
        #[diplomat::attr(auto, named_constructor)]
        #[diplomat::attr(dotnet, disable)]
        pub fn cycle<'a: 'b, 'b: 'c, 'c: 'a, 'x>(
            hold: &Two<'x, 'b>,
            nohold: &'x One<'x>,
        ) -> Box<One<'a>> {
            let _ = (hold, nohold);
            unimplemented!()
        }

        // Holds: [a, b, c, d]
        #[diplomat::attr(auto, named_constructor)]
        #[diplomat::attr(dotnet, disable)]
        pub fn many_dependents<'a, 'b: 'a, 'c: 'a, 'd: 'b + 'x, 'x, 'y>(
            a: &'x One<'a>,
            b: &'b One<'a>,
            c: &Two<'x, 'c>,
            d: &'x Two<'d, 'y>,
            nohold: &'x Two<'x, 'y>,
        ) -> Box<One<'a>> {
            let _ = (a, b, c, d, nohold);
            unimplemented!()
        }

        // Holds: [hold]
        #[diplomat::attr(auto, named_constructor)]
        #[diplomat::attr(dotnet, disable)]
        pub fn return_outlives_param<'short, 'long: 'short>(
            hold: &Two<'long, 'short>,
            nohold: &'short One<'short>,
        ) -> Box<One<'long>> {
            let _ = (hold, nohold);
            unimplemented!()
        }

        // Holds: [top, left, right, bottom]
        #[diplomat::attr(auto, named_constructor)]
        #[diplomat::attr(dotnet, disable)]
        pub fn diamond_top<'top, 'left: 'top, 'right: 'top, 'bottom: 'left + 'right>(
            top: &One<'top>,
            left: &One<'left>,
            right: &One<'right>,
            bottom: &One<'bottom>,
        ) -> Box<One<'top>> {
            Box::new(match 0 {
                0 => *bottom,
                1 => *left,
                2 => *right,
                _ => *top,
            })
        }

        // Holds: [left, bottom]
        #[diplomat::attr(auto, named_constructor)]
        #[diplomat::attr(dotnet, disable)]
        pub fn diamond_left<'top, 'left: 'top, 'right: 'top, 'bottom: 'left + 'right>(
            top: &One<'top>,
            left: &One<'left>,
            right: &One<'right>,
            bottom: &One<'bottom>,
        ) -> Box<One<'left>> {
            let _ = (top, right);
            Box::new(match 0 {
                0 => *bottom,
                _ => *left,
            })
        }

        // Holds: [right, bottom]
        #[diplomat::attr(auto, named_constructor)]
        #[diplomat::attr(dotnet, disable)]
        pub fn diamond_right<'top, 'left: 'top, 'right: 'top, 'bottom: 'left + 'right>(
            top: &One<'top>,
            left: &One<'left>,
            right: &One<'right>,
            bottom: &One<'bottom>,
        ) -> Box<One<'right>> {
            let _ = (top, left);
            Box::new(match 0 {
                0 => *bottom,
                _ => *right,
            })
        }

        // Holds: [bottom]
        #[diplomat::attr(auto, named_constructor)]
        #[diplomat::attr(dotnet, disable)]
        pub fn diamond_bottom<'top, 'left: 'top, 'right: 'top, 'bottom: 'left + 'right>(
            top: &One<'top>,
            left: &One<'left>,
            right: &One<'right>,
            bottom: &One<'bottom>,
        ) -> Box<One<'bottom>> {
            let _ = (top, left, right);
            Box::new(*bottom)
        }

        // Holds: [a, b, c, d]
        #[diplomat::attr(auto, named_constructor)]
        #[diplomat::attr(dotnet, disable)]
        pub fn diamond_and_nested_types<'a, 'b: 'a, 'c: 'b, 'd: 'b + 'c, 'x, 'y>(
            a: &One<'a>,
            b: &'y One<'b>,
            c: &One<'c>,
            d: &One<'d>,
            nohold: &One<'x>,
        ) -> Box<One<'a>> {
            let _ = nohold;
            Box::new(match 0 {
                0 => *a,
                1 => *b,
                2 => *c,
                _ => *d,
            })
        }

        // Holds: [implicit_hold, explicit_hold]
        #[allow(clippy::extra_unused_lifetimes)]
        #[diplomat::attr(auto, named_constructor)]
        #[diplomat::attr(dotnet, disable)]
        pub fn implicit_bounds<'a, 'b: 'a, 'c: 'b, 'd: 'c, 'x, 'y>(
            explicit_hold: &'d One<'x>, // implies that 'x: 'd
            implicit_hold: &One<'x>,
            nohold: &One<'y>,
        ) -> Box<One<'a>> {
            let _ = nohold;
            Box::new(match 0 {
                0 => *explicit_hold,
                _ => *implicit_hold,
            })
        }

        // Holds: [a, b, c]
        #[allow(clippy::needless_lifetimes)]
        #[diplomat::attr(auto, named_constructor)]
        #[diplomat::attr(dotnet, disable)]
        pub fn implicit_bounds_deep<'a, 'b, 'c, 'd, 'x>(
            explicit_: &'a One<'b>,
            implicit_1: &'b One<'c>,
            implicit_2: &'c One<'d>,
            nohold: &'x One<'x>,
        ) -> Box<One<'a>> {
            let _ = nohold;
            Box::new(match 0 {
                0 => *explicit_,
                1 => *implicit_1,
                _ => *implicit_2,
            })
        }
    }

    // Test a common iterator pattern for exposing vectors of native elements
    // The Vec type stores the underlying type, and when it returns accessors, it does so
    // via transparent_convert and non-owning references. Iterators, iterables, and getters
    // are all handled via attributes, which may have slightly different codepaths.
    #[diplomat::opaque]
    #[diplomat::attr(dotnet, manually_disposable)]
    #[diplomat::transparent_convert]
    #[diplomat::attr(demo_gen, disable)]
    pub struct OpaqueThin(pub crate::lifetimes::Internal);

    impl OpaqueThin {
        #[diplomat::attr(auto, getter)]
        pub fn a(&self) -> i32 {
            self.0.a
        }
        #[diplomat::attr(auto, getter)]
        pub fn b(&self) -> f32 {
            self.0.b
        }

        #[diplomat::attr(auto, getter)]
        pub fn c(&self, w: &mut DiplomatWrite) {
            w.write_str(&self.0.c).unwrap();
        }
    }

    #[diplomat::opaque_mut]
    pub struct OpaqueThinIter<'a>(pub std::slice::Iter<'a, crate::lifetimes::Internal>);

    impl<'a> OpaqueThinIter<'a> {
        #[diplomat::attr(auto, iterator)]
        pub fn next(&'a mut self) -> Option<&'a OpaqueThin> {
            self.0.next().map(OpaqueThin::transparent_convert)
        }
    }

    #[diplomat::opaque_mut]
    pub struct OpaqueThinVec(std::vec::Vec<crate::lifetimes::Internal>);

    impl OpaqueThinVec {
        #[diplomat::attr(auto, constructor)]
        #[diplomat::attr(dotnet, disable)]
        pub fn create(a: &[i32], b: &[f32], c: &DiplomatUnvalidatedUtf8) -> Box<Self> {
            assert!(a.len() == b.len(), "arrays must be of equal size");
            Box::new(Self(
                a.iter()
                    .zip(b.iter())
                    .map(|(a, b)| crate::lifetimes::Internal {
                        a: *a,
                        b: *b,
                        c: String::from_utf8(c.to_vec()).unwrap(),
                    })
                    .collect(),
            ))
        }

        // The .NET backend disables the slice-based `create`, so the dotnet
        // borrowed-return tests need a constructor they can call from C# to get
        // a real owner to borrow `First()`/`Get()` out of.
        #[diplomat::attr(not(dotnet), disable)]
        pub fn create_single(a: i32, b: f32, c: &DiplomatUnvalidatedUtf8) -> Box<Self> {
            Box::new(Self(vec![crate::lifetimes::Internal {
                a,
                b,
                c: String::from_utf8(c.to_vec()).unwrap(),
            }]))
        }

        // dotnet-only: the borrowed-return aliasing test replaces the owner's
        // heap-backed `String` here and reads it back through `first` to prove
        // the borrow isn't a copy. There is no matching getter, so this is also
        // the one accessor here that has to render as a write-only property.
        #[diplomat::attr(not(dotnet), disable)]
        #[diplomat::attr(auto, setter = "first_c")]
        pub fn set_first_c(&mut self, value: &DiplomatUnvalidatedUtf8) {
            if let Some(first) = self.0.first_mut() {
                first.c = String::from_utf8(value.to_vec()).unwrap();
            }
        }

        #[diplomat::attr(auto, iterable)]
        #[allow(clippy::should_implement_trait)]
        pub fn iter<'a>(&'a self) -> Box<OpaqueThinIter<'a>> {
            Box::new(OpaqueThinIter(self.0.iter()))
        }

        #[diplomat::attr(nanobind, rename = "__len__")]
        #[allow(clippy::len_without_is_empty)]
        pub fn len(&self) -> usize {
            self.0.len()
        }

        #[diplomat::attr(auto, indexer)]
        pub fn get<'a>(&'a self, idx: usize) -> Option<&'a OpaqueThin> {
            self.0.get(idx).map(OpaqueThin::transparent_convert)
        }

        #[diplomat::attr(auto, getter)]
        #[diplomat::attr(dart, rename = "firstelement")]
        pub fn first<'a>(&'a self) -> Option<&'a OpaqueThin> {
            self.0.get(0).map(OpaqueThin::transparent_convert)
        }

        #[diplomat::attr(not(dotnet), disable)]
        pub fn try_first<'a>(&'a self, fail: bool) -> Result<&'a OpaqueThin, ()> {
            if fail {
                Err(())
            } else {
                self.0
                    .first()
                    .map(OpaqueThin::transparent_convert)
                    .ok_or(())
            }
        }

        #[diplomat::attr(not(dotnet), disable)]
        pub fn try_get<'a>(&'a self, idx: usize, fail: bool) -> Result<Option<&'a OpaqueThin>, ()> {
            if fail {
                Err(())
            } else {
                Ok(self.0.get(idx).map(OpaqueThin::transparent_convert))
            }
        }

        #[diplomat::attr(not(dotnet), disable)]
        pub fn try_iter<'a>(&'a self, fail: bool) -> Result<Box<OpaqueThinIter<'a>>, ()> {
            if fail {
                Err(())
            } else {
                Ok(Box::new(OpaqueThinIter(self.0.iter())))
            }
        }

        #[diplomat::attr(not(dotnet), disable)]
        pub fn optional_iter<'a>(&'a self, some: bool) -> Option<Box<OpaqueThinIter<'a>>> {
            if some {
                Some(Box::new(OpaqueThinIter(self.0.iter())))
            } else {
                None
            }
        }

        // Ok is owned (no edges), so any keep-alive edges ride on the thrown
        // exception and its inner error rather than on a success wrapper.
        #[diplomat::attr(not(dotnet), disable)]
        pub fn try_borrow<'a>(&'a self, fail: bool) -> Result<i32, Box<BorrowingError<'a>>> {
            if fail {
                Err(Box::new(BorrowingError(self)))
            } else {
                Ok(i32::try_from(self.0.len()).unwrap())
            }
        }
    }

    // A borrowing opaque error: a non-owning reference into the Vec it came
    // from, so a caught exception must root that owner or reads back through
    // the borrow would dangle.
    #[diplomat::attr(not(dotnet), disable)]
    #[diplomat::opaque]
    pub struct BorrowingError<'a>(&'a OpaqueThinVec);

    impl<'a> BorrowingError<'a> {
        // A real non-owning view into the owner's storage rather than a
        // copied-out value, so reads go through the live borrow into the owner.
        pub fn owner_first<'b>(&'b self) -> Option<&'b OpaqueThin> {
            let owner = self.0;
            owner.0.first().map(OpaqueThin::transparent_convert)
        }
    }

    // GC-race probe for the GC.KeepAlive fix: `drops_during_spin` sleeps without
    // touching `self`, then reports drops during the call — >= 1 means the
    // receiver was finalized mid-call (the UAF). dotnet-only to avoid churning
    // other backends.
    #[diplomat::attr(not(dotnet), disable)]
    #[diplomat::opaque]
    pub struct GcRaceProbe(super::DropRecord);

    impl GcRaceProbe {
        pub fn create() -> Box<Self> {
            Box::new(GcRaceProbe(super::DropRecord::counted(&super::PROBE_DROPS)))
        }

        pub fn drops_during_spin(&self, millis: u64) -> u64 {
            let before = super::PROBE_DROPS.load(super::Ordering::SeqCst);
            std::thread::sleep(std::time::Duration::from_millis(millis));
            super::PROBE_DROPS.load(super::Ordering::SeqCst) - before
        }
    }

    // Dedicated drop probes for dotnet opt-in IDisposable behavior:
    // one unmarked opaque (finalizer-only default), and one opt-in opaque.
    #[diplomat::attr(not(dotnet), disable)]
    #[diplomat::opaque]
    pub struct DefaultDropProbe(super::DropRecord);

    impl DefaultDropProbe {
        pub fn create() -> Box<Self> {
            Box::new(Self(super::DropRecord::counted(
                &super::DEFAULT_DROP_PROBE_DROPS,
            )))
        }

        pub fn reset_drop_count() {
            super::DEFAULT_DROP_PROBE_DROPS.store(0, super::Ordering::SeqCst);
        }

        pub fn drop_count() -> u64 {
            super::DEFAULT_DROP_PROBE_DROPS.load(super::Ordering::SeqCst)
        }
    }

    #[diplomat::attr(not(dotnet), disable)]
    #[diplomat::attr(dotnet, manually_disposable)]
    #[diplomat::opaque]
    pub struct DisposableDropProbe(super::DropRecord);

    impl DisposableDropProbe {
        pub fn create() -> Box<Self> {
            Box::new(Self(super::DropRecord::counted(
                &super::DISPOSABLE_DROP_PROBE_DROPS,
            )))
        }

        /// Exists so C# tests can observe that Dispose() invalidates the wrapper.
        pub fn is_alive(&self) -> bool {
            true
        }

        pub fn reset_drop_count() {
            super::DISPOSABLE_DROP_PROBE_DROPS.store(0, super::Ordering::SeqCst);
        }

        pub fn drop_count() -> u64 {
            super::DISPOSABLE_DROP_PROBE_DROPS.load(super::Ordering::SeqCst)
        }
    }

    // ── .NET managed source-edge fixtures ──────────────────────────────────
    //
    // These fixtures cover source-handle reachability, transitive cleanup,
    // and independent child disposal.

    #[diplomat::attr(not(dotnet), disable)]
    #[diplomat::opaque]
    pub struct RcSource(u64, super::DropRecord);

    impl RcSource {
        pub fn create(id: u64) -> Box<Self> {
            Box::new(Self(
                id,
                super::DropRecord::counted(&super::RC_SOURCE_DROPS),
            ))
        }

        pub fn id(&self) -> u64 {
            self.0
        }

        /// A borrowed (non-owning) view of `self` held by a managed source edge.
        pub fn view<'b>(&'b self) -> &'b Self {
            self
        }

        /// An owned wrapper with its own resource and a managed source edge.
        pub fn make_dependent<'b>(&'b self) -> Box<RcDependent<'b>> {
            Box::new(RcDependent(
                self,
                self.0,
                super::DropRecord::counted(&super::RC_DEPENDENT_DROPS),
            ))
        }

        pub fn reset_drop_stats() {
            super::RC_SOURCE_DROPS.store(0, super::Ordering::SeqCst);
        }

        pub fn drop_count() -> u64 {
            super::RC_SOURCE_DROPS.load(super::Ordering::SeqCst)
        }
    }

    #[diplomat::attr(not(dotnet), disable)]
    #[diplomat::opaque]
    pub struct RcDependent<'a>(&'a RcSource, u64, super::DropRecord);

    impl<'a> RcDependent<'a> {
        pub fn id(&self) -> u64 {
            self.1
        }

        pub fn source_id(&self) -> u64 {
            self.0 .0
        }

        /// A second, transitive layer: `RcDependent2` borrows `self`, not the
        /// source directly.
        pub fn make_dependent2<'b>(&'b self) -> Box<RcDependent2<'b, 'a>> {
            Box::new(RcDependent2(
                self,
                self.1,
                super::DropRecord::counted(&super::RC_DEPENDENT2_DROPS),
            ))
        }

        pub fn reset_drop_stats() {
            super::RC_DEPENDENT_DROPS.store(0, super::Ordering::SeqCst);
        }

        pub fn drop_count() -> u64 {
            super::RC_DEPENDENT_DROPS.load(super::Ordering::SeqCst)
        }
    }

    #[diplomat::attr(not(dotnet), disable)]
    #[diplomat::attr(dotnet, manually_disposable)]
    #[diplomat::opaque]
    pub struct RcDependent2<'b, 'a: 'b>(&'b RcDependent<'a>, u64, super::DropRecord);

    impl<'b, 'a: 'b> RcDependent2<'b, 'a> {
        pub fn id(&self) -> u64 {
            self.1
        }

        pub fn reset_drop_stats() {
            super::RC_DEPENDENT2_DROPS.store(0, super::Ordering::SeqCst);
        }

        pub fn drop_count() -> u64 {
            super::RC_DEPENDENT2_DROPS.load(super::Ordering::SeqCst)
        }
    }

    #[diplomat::attr(not(dotnet), disable)]
    #[diplomat::opaque]
    pub struct RcFinalizerSource(u64, super::DropRecord);

    impl RcFinalizerSource {
        pub fn create(id: u64) -> Box<Self> {
            Box::new(Self(
                id,
                super::DropRecord::counted(&super::RC_FINALIZER_SOURCE_DROPS),
            ))
        }

        pub fn id(&self) -> u64 {
            self.0
        }

        pub fn make_dependent<'b>(&'b self) -> Box<RcFinalizerDependent<'b>> {
            Box::new(RcFinalizerDependent(
                self,
                self.0,
                super::DropRecord::counted(&super::RC_FINALIZER_DEPENDENT_DROPS),
            ))
        }

        pub fn reset_drop_stats() {
            super::RC_FINALIZER_SOURCE_DROPS.store(0, super::Ordering::SeqCst);
        }

        pub fn drop_count() -> u64 {
            super::RC_FINALIZER_SOURCE_DROPS.load(super::Ordering::SeqCst)
        }
    }

    #[diplomat::attr(not(dotnet), disable)]
    #[diplomat::opaque]
    pub struct RcFinalizerDependent<'a>(&'a RcFinalizerSource, u64, super::DropRecord);

    impl<'a> RcFinalizerDependent<'a> {
        pub fn id(&self) -> u64 {
            self.1
        }

        pub fn reset_drop_stats() {
            super::RC_FINALIZER_DEPENDENT_DROPS.store(0, super::Ordering::SeqCst);
        }

        pub fn drop_count() -> u64 {
            super::RC_FINALIZER_DEPENDENT_DROPS.load(super::Ordering::SeqCst)
        }
    }

    // ── Pin-lifetime regression fixture ─────────────────────────────────────
    //
    // The checksum is saved as owned state before the native resource crosses
    // the binding boundary. Field teardown never reads borrowed parent data.
    #[diplomat::attr(not(dotnet), disable)]
    #[diplomat::opaque]
    pub struct PinnedRcSource<'a>(u64, super::DropRecord, std::marker::PhantomData<&'a [u8]>);

    impl<'a> PinnedRcSource<'a> {
        pub fn create(data: &'a [u8]) -> Box<Self> {
            let checksum = data.iter().map(|&b| b as u64).sum();
            Box::new(Self(
                checksum,
                super::DropRecord::checksummed(
                    &super::PINNED_RC_SOURCE_DROPS,
                    &super::PINNED_RC_SOURCE_DROP_CHECKSUM,
                    checksum,
                ),
                std::marker::PhantomData,
            ))
        }

        /// An owned wrapper with its own Rust destructor that also borrows
        /// `self`'s lifetime, exactly like `RcSource::make_dependent` — but
        /// `self` here ALSO owns a pinned input buffer of its own.
        pub fn make_dependent<'b>(&'b self) -> Box<PinnedRcDependent<'b>> {
            Box::new(PinnedRcDependent(
                self,
                super::DropRecord::counted(&super::PINNED_RC_DEPENDENT_DROPS),
            ))
        }

        pub fn reset_drop_stats() {
            super::PINNED_RC_SOURCE_DROPS.store(0, super::Ordering::SeqCst);
            super::PINNED_RC_SOURCE_DROP_CHECKSUM.store(0, super::Ordering::SeqCst);
        }

        pub fn drop_count() -> u64 {
            super::PINNED_RC_SOURCE_DROPS.load(super::Ordering::SeqCst)
        }

        /// Checksum saved before the native resource is handed to the binding.
        pub fn drop_checksum() -> u64 {
            super::PINNED_RC_SOURCE_DROP_CHECKSUM.load(super::Ordering::SeqCst)
        }
    }

    #[diplomat::attr(not(dotnet), disable)]
    #[diplomat::attr(dotnet, manually_disposable)]
    #[diplomat::opaque]
    pub struct PinnedRcDependent<'a>(&'a PinnedRcSource<'a>, super::DropRecord);

    impl<'a> PinnedRcDependent<'a> {
        pub fn source_checksum(&self) -> u64 {
            self.0 .0
        }

        pub fn reset_drop_stats() {
            super::PINNED_RC_DEPENDENT_DROPS.store(0, super::Ordering::SeqCst);
        }

        pub fn drop_count() -> u64 {
            super::PINNED_RC_DEPENDENT_DROPS.load(super::Ordering::SeqCst)
        }
    }

    // ── .NET exclusive-borrow fixtures ─────────────────────────────────────
    //
    // A value born from `&mut self` is its source's only writer, so it keeps
    // the exclusive borrow until disposed. The generator therefore requires
    // such returned types to be `manually_disposable`.

    #[diplomat::attr(not(dotnet), disable)]
    #[diplomat::opaque_mut]
    pub struct ExclusiveSource(ExclusiveView);

    impl ExclusiveSource {
        pub fn create(value: u64) -> Box<Self> {
            Box::new(Self(ExclusiveView { value }))
        }

        pub fn value(&self) -> u64 {
            self.0.value
        }

        pub fn set_value(&mut self, value: u64) {
            self.0.value = value;
        }

        pub fn view<'a>(&'a self) -> &'a ExclusiveView {
            &self.0
        }

        pub fn view_mut<'a>(&'a mut self) -> &'a mut ExclusiveView {
            &mut self.0
        }

        pub fn take_writer<'a>(&'a mut self) -> Box<ExclusiveWriter<'a>> {
            Box::new(ExclusiveWriter(&mut self.0))
        }
    }

    #[diplomat::attr(not(dotnet), disable)]
    #[diplomat::attr(dotnet, manually_disposable)]
    #[diplomat::opaque_mut]
    pub struct ExclusiveView {
        value: u64,
    }

    impl ExclusiveView {
        pub fn value(&self) -> u64 {
            self.value
        }

        pub fn add(&mut self, delta: u64) {
            self.value += delta;
        }
    }

    #[diplomat::attr(not(dotnet), disable)]
    #[diplomat::attr(dotnet, manually_disposable)]
    #[diplomat::opaque_mut]
    pub struct ExclusiveWriter<'a>(&'a mut ExclusiveView);

    impl<'a> ExclusiveWriter<'a> {
        pub fn add(&mut self, delta: u64) {
            self.0.value += delta;
        }
    }

    #[diplomat::attr(not(any(dotnet, rust)), disable)]
    #[diplomat::opaque_mut]
    pub struct StoredBorrowTarget(super::DropRecord);

    impl StoredBorrowTarget {
        pub fn create() -> Box<Self> {
            Box::new(Self(super::DropRecord::counted(
                &super::STORED_BORROW_TARGET_DROPS,
            )))
        }

        pub fn make_holder<'a>(&'a self) -> Box<StoredBorrowHolder<'a>> {
            Box::new(StoredBorrowHolder(core::cell::RefCell::new(self)))
        }

        // `StoredBorrowBanana` is not generated for Rust
        #[diplomat::attr(rust, disable)]
        pub fn make_banana<'y>(&'y self) -> Box<StoredBorrowBanana<'y>> {
            Box::new(StoredBorrowBanana(self))
        }

        // `StoredBorrowBanana` is not generated for Rust
        #[diplomat::attr(rust, disable)]
        /// Stores `self` in `holder` and also returns a value borrowing it.
        pub fn lend_to<'a>(
            &'a self,
            holder: &StoredBorrowHolder<'a>,
        ) -> Box<StoredBorrowBanana<'a>> {
            *holder.0.borrow_mut() = self;
            Box::new(StoredBorrowBanana(self))
        }

        pub fn touch(&mut self) {}

        pub fn reset_drop_count() {
            super::STORED_BORROW_TARGET_DROPS.store(0, super::Ordering::SeqCst);
        }

        pub fn drop_count() -> u64 {
            super::STORED_BORROW_TARGET_DROPS.load(super::Ordering::SeqCst)
        }
    }

    #[diplomat::attr(not(any(dotnet, rust)), disable)]
    #[diplomat::opaque_mut]
    #[diplomat::invariant]
    pub struct StoredBorrowHolder<'a>(core::cell::RefCell<&'a StoredBorrowTarget>);

    impl<'a> StoredBorrowHolder<'a> {
        pub fn store(&'a self, target: &'a StoredBorrowTarget) {
            *self.0.borrow_mut() = target;
        }

        pub fn view<'b>(&'b self) -> &'b StoredBorrowHolder<'a> {
            self
        }

        pub fn touch(&mut self) {}
    }

    #[diplomat::attr(not(dotnet), disable)]
    #[diplomat::opaque]
    #[diplomat::attr(dotnet, manually_disposable)]
    #[diplomat::invariant]
    pub struct StoredBorrowExclusiveHolder<'a>(
        core::cell::RefCell<Option<&'a mut StoredBorrowTarget>>,
    );

    impl<'a> StoredBorrowExclusiveHolder<'a> {
        pub fn create() -> Box<StoredBorrowExclusiveHolder<'a>> {
            Box::new(Self(core::cell::RefCell::new(None)))
        }

        pub fn store(&self, target: &'a mut StoredBorrowTarget) {
            *self.0.borrow_mut() = Some(target);
        }

        pub fn store_then_fail(&self, target: &'a mut StoredBorrowTarget) -> Result<(), ()> {
            *self.0.borrow_mut() = Some(target);
            Err(())
        }

        pub fn store_and_count(&self, target: &'a mut StoredBorrowTarget) -> u32 {
            *self.0.borrow_mut() = Some(target);
            1
        }

        /// Stores `target` in `apple`, so `apple` must keep it even after `self` is gone.
        pub fn store_chain<'b: 'a>(
            &self,
            apple: &'a mut StoredBorrowApple<'b>,
            target: &'b StoredBorrowTarget,
        ) {
            apple.store_mut(target);
        }
    }

    #[diplomat::attr(not(dotnet), disable)]
    #[diplomat::opaque]
    pub struct StoredBorrowBanana<'y>(&'y StoredBorrowTarget);

    #[diplomat::attr(not(dotnet), disable)]
    #[diplomat::opaque_mut]
    #[diplomat::invariant]
    pub struct StoredBorrowApple<'x>(
        core::cell::RefCell<Option<&'x StoredBorrowTarget>>,
        core::cell::RefCell<Option<&'x StoredBorrowBanana<'x>>>,
    );

    impl<'x> StoredBorrowApple<'x> {
        pub fn create() -> Box<StoredBorrowApple<'x>> {
            Box::new(Self(
                core::cell::RefCell::new(None),
                core::cell::RefCell::new(None),
            ))
        }

        /// Copies the target `banana` borrows, not `banana` itself.
        pub fn take<'y: 'x>(&self, banana: &StoredBorrowBanana<'y>) {
            *self.0.borrow_mut() = Some(banana.0);
        }

        pub fn keep<'y: 'x>(&self, banana: &'x StoredBorrowBanana<'y>) {
            *self.1.borrow_mut() = Some(banana);
        }

        pub fn store_mut(&mut self, target: &'x StoredBorrowTarget) {
            *self.0.get_mut() = Some(target);
        }
    }
}

// Bumped by GcRaceProbe's Drop. Outside the bridge so the macro doesn't see it.
pub(crate) static PROBE_DROPS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
pub(crate) static DEFAULT_DROP_PROBE_DROPS: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);
pub(crate) static DISPOSABLE_DROP_PROBE_DROPS: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);
pub(crate) use std::sync::atomic::Ordering;

pub(crate) static RC_SOURCE_DROPS: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);
pub(crate) static RC_DEPENDENT_DROPS: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);
pub(crate) static RC_DEPENDENT2_DROPS: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);

pub(crate) static RC_FINALIZER_SOURCE_DROPS: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);
pub(crate) static RC_FINALIZER_DEPENDENT_DROPS: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);

pub(crate) static PINNED_RC_SOURCE_DROPS: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);
pub(crate) static PINNED_RC_SOURCE_DROP_CHECKSUM: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);
pub(crate) static PINNED_RC_DEPENDENT_DROPS: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);

pub(crate) static STORED_BORROW_TARGET_DROPS: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);

#[derive(Copy, Clone)]
pub struct One<'a>(&'a ());

#[derive(Copy, Clone)]
pub struct Two<'a, 'b>(&'a (), &'b ());

pub struct Internal {
    a: i32,
    b: f32,
    c: String,
}
