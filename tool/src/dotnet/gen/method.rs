//! Method composition vocabulary — how a single HIR `Method` turns into
//! the C# fragments that templates consume.
//!
//! Both inputs and outputs are layer-agnostic at the data level — variants
//! name the *kind* of type ("Opaque", "Struct", "Primitive", …) and the raw
//! vs idiomatic C# spellings come from view methods. Body-shape decisions
//! (the disposed check, the `new T(...)` wrap, the `FromFFI` bridge) live
//! in the templates, where the C# code naturally lives.
//!
//! ## What lives here
//!
//! * [`DotnetReturnType`] — return-side vocabulary. Predicates +
//!   `as_raw` / `as_idiomatic` let templates pick the right spelling and
//!   render the right body shape.
//! * [`DotnetInputs`] — input-side vocabulary. Three precomputed,
//!   comma-joined strings: one for the raw extern decl, one for the
//!   idiomatic method decl (no self), one for the raw call args.
//! * [`MethodInfo`] — one method's render data; consumed by every template.

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::{self, Display},
};

use diplomat_core::hir::{
    self,
    borrowing_param::{BorrowedLifetimeInfo, LifetimeEdgeKind, ParamBorrowInfo},
    MaybeOwn, Method, SpecialMethod,
};
use heck::ToUpperCamelCase;

use crate::dotnet::r#gen::fillable::{
    DotnetErrorType, DotnetOption, DotnetResult, ErrorInfo, OptionInfo,
};

use super::accessor::{AccessorInfo, AccessorKind, AccessorMarshal, AccessorValue};
use super::{
    callback::{
        CallbackEnumFieldCheck, CallbackValue, DotnetCallback, DotnetCallbackParam,
        OwnedOpaqueParam,
    },
    DotnetPrimitives, ItemGenContext,
};

#[derive(Debug, Clone)]
pub(crate) struct RawExprParseError {
    value: String,
}

impl Display for RawExprParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "unsupported .NET raw expression: {}", self.value)
    }
}

/// Builds the C# expression that carries every direct opaque borrow source for
/// one output arm. The source lease is moved into the returned resource handle;
/// no native ownership claim is created.
pub(crate) fn dependencies_array_expr(sources: &[String]) -> String {
    if sources.is_empty() {
        "System.Array.Empty<ILifetimeEdge?>()".to_string()
    } else {
        format!("new ILifetimeEdge?[] {{ {} }}", sources.join(", "))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RawExprKind {
    Result,
    ResultOk,
    ResultErr,
    ResultValue,
    ResultOkValue,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RawExpr {
    local: String,
    kind: RawExprKind,
}

impl RawExpr {
    fn local(local: impl Into<String>) -> Self {
        Self {
            local: local.into(),
            kind: RawExprKind::Result,
        }
    }

    fn local_ok(local: impl Into<String>) -> Self {
        Self {
            local: local.into(),
            kind: RawExprKind::ResultOk,
        }
    }

    fn local_err(local: impl Into<String>) -> Self {
        Self {
            local: local.into(),
            kind: RawExprKind::ResultErr,
        }
    }

    fn option_value(self) -> Self {
        let kind = match self.kind {
            RawExprKind::Result => RawExprKind::ResultValue,
            RawExprKind::ResultOk => RawExprKind::ResultOkValue,
            _ => panic!("{self} cannot be read as an option value"),
        };
        Self {
            local: self.local,
            kind,
        }
    }

    fn is_some_expr(&self) -> String {
        format!("{self}.IsSome")
    }
}

impl TryFrom<&str> for RawExpr {
    type Error = RawExprParseError;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        let (local, kind) = match value {
            "result" => ("result", RawExprKind::Result),
            "result.Ok" => ("result", RawExprKind::ResultOk),
            "result.Err" => ("result", RawExprKind::ResultErr),
            "result.Value" => ("result", RawExprKind::ResultValue),
            "result.Ok.Value" => ("result", RawExprKind::ResultOkValue),
            _ => {
                return Err(RawExprParseError {
                    value: value.to_string(),
                })
            }
        };
        Ok(Self {
            local: local.to_string(),
            kind,
        })
    }
}

impl Display for RawExpr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.kind {
            RawExprKind::Result => write!(f, "{}", self.local),
            RawExprKind::ResultOk => write!(f, "{}.Ok", self.local),
            RawExprKind::ResultErr => write!(f, "{}.Err", self.local),
            RawExprKind::ResultValue => write!(f, "{}.Value", self.local),
            RawExprKind::ResultOkValue => write!(f, "{}.Ok.Value", self.local),
        }
    }
}

/// Context from the type-level codegen call site that a bare HIR method
/// does not carry by itself.
///
/// This matters for callback helper naming: `hir::Type::Callback` describes
/// the callback signature, but not the owner type whose method contains it.
#[derive(Clone, Copy)]
pub(super) struct StructMethodContext<'ctx> {
    owner: hir::TypeId,
    method: &'ctx Method,
}

impl<'ctx> StructMethodContext<'ctx> {
    pub(super) fn new(owner: hir::TypeId, method: &'ctx Method) -> Self {
        Self { owner, method }
    }

    pub(super) fn owner(&self) -> hir::TypeId {
        self.owner
    }

    pub(super) fn method(&self) -> &'ctx Method {
        self.method
    }

    pub(super) fn method_abi_name(&self) -> &str {
        self.method.abi_name.as_str()
    }

    /// A setter renders as a property accessor, whose incoming value is always
    /// the implicit `value` — the Rust parameter name is not in scope there, and
    /// a parameter inside a property has to marshal as the property's type.
    pub(super) fn is_setter(&self) -> bool {
        matches!(
            self.method.attrs.special_method,
            Some(SpecialMethod::Setter(_))
        )
    }
}

pub(super) struct MethodInputContext<'ctx> {
    method: StructMethodContext<'ctx>,
    param: &'ctx hir::Param,
    raw_name: String,
    local_name: String,
}

impl<'ctx> MethodInputContext<'ctx> {
    fn new(
        method: StructMethodContext<'ctx>,
        param: &'ctx hir::Param,
        raw_name: String,
        local_name: String,
    ) -> Self {
        Self {
            method,
            param,
            raw_name,
            local_name,
        }
    }

    pub(super) fn method(&self) -> StructMethodContext<'ctx> {
        self.method
    }

    fn param(&self) -> &'ctx hir::Param {
        self.param
    }

    /// The parameter's name in the P/Invoke declaration: always the Rust one,
    /// escaped. The raw layer is a plain method however the idiomatic layer
    /// presents it, so a setter's `value` alias must not reach it.
    pub(super) fn raw_name(&self) -> &str {
        &self.raw_name
    }

    /// The value's name inside the idiomatic body. A C# property setter receives
    /// its argument as the implicit `value`, and the Rust parameter name is not
    /// in scope there, so a setter aliases to `value` and everything the body
    /// emits — the parameter list, the call argument, the checks — follows it.
    pub(super) fn local_name(&self) -> &str {
        &self.local_name
    }

    /// Base identifier for body-local names (`{base}Ptr`, `{base}Bytes`), which
    /// tracks `local_name` for the same reason, minus the escaping: a local
    /// derived from a param named `this` is `thisPtr`, not `@thisPtr`.
    pub(super) fn local_base(&self) -> &str {
        if self.method.is_setter() {
            "value"
        } else {
            self.rust_ident()
        }
    }

    /// The parameter's Rust identifier, unescaped and never aliased — for names
    /// that must stay stable no matter how the accessor is presented, like the
    /// generated callback helper type.
    pub(super) fn rust_ident(&self) -> &str {
        self.param.name.as_str()
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Return type
// ─────────────────────────────────────────────────────────────────────────────

/// Who frees the pointer behind a returned opaque wrapper. An owned return
/// (`Box<T>`) is the C# side's to free; a borrowed return (`&T`) belongs to
/// Rust, so the wrapper must never free it. We carry this as a named pair
/// rather than a bare `bool` so the construction site reads as what it means.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Ownership {
    Owned,
    Borrowed(hir::Mutability),
}

impl Ownership {
    fn is_owned(self) -> bool {
        matches!(self, Self::Owned)
    }
}

/// Element type carried by a borrowed slice/string return
/// (`DiplomatBorrowedSpan<T>`). Distinct from [`DotnetPrimitives`] because
/// `char` (a UTF-16 code unit) isn't a Rust primitive type being lowered —
/// it's the C# wire element type a string encoding picks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BorrowedSpanElement {
    Byte,
    UInt32,
    Char,
}

impl BorrowedSpanElement {
    pub(super) fn element_type(self) -> &'static str {
        match self {
            Self::Byte => "byte",
            Self::UInt32 => "uint",
            Self::Char => "char",
        }
    }

    /// The raw wire struct this element type is pinned onto — same structs
    /// used for input slices (`DiplomatSliceU8`/`DiplomatSliceU32`/`DiplomatSliceU16`).
    pub(super) fn wire_struct(self) -> &'static str {
        match self {
            Self::Byte => "DiplomatSliceU8",
            Self::UInt32 => "DiplomatSliceU32",
            Self::Char => "DiplomatSliceU16",
        }
    }

    /// PascalCase token for embedding in generated *type names*.
    pub(super) fn name_token(self) -> &'static str {
        match self {
            Self::Byte => "Byte",
            Self::UInt32 => "UInt32",
            Self::Char => "Char",
        }
    }
}

/// The return type of a method, expressed once. The variant names the
/// *kind*; [`Display`] writes the bare C# name; templates branch on kind
/// via `is_*` predicates and supply the kind-specific bits (the `*` for
/// opaque in raw externs, the `new T(...)` wrap, the `T.FromFFI(...)` bridge).
#[derive(Debug, Clone)]
pub(crate) enum DotnetReturnType {
    Primitive(DotnetPrimitives),
    /// `Box<T>` / `&T` / `&mut T` opaque return. Carries the bare name
    /// (`"Color"`). Raw externs append `*`; idiomatic wrappers don't.
    Opaque(String),
    /// Returnable struct (by-value). Carries the bare name (`"Point2D"`).
    Struct(String),
    /// Enum return by value. Carries the bare name (`"ShaVariant"`). Same
    /// shape as a primitive at the C ABI (an integer discriminant) —
    /// neither raw extern nor idiomatic surface needs marshalling glue.
    Enum(String),
    /// A borrowed slice/string return (`&'a str` / `&'a DiplomatStr` /
    /// `&'a DiplomatStr16` / `&'a [u8]` / `&'a [u32]`) — a zero-copy view
    /// over Rust-owned memory, wrapped in `DiplomatBorrowedSpan<T>` and
    /// rooted with keep-alive edges the same way a borrowed opaque return is.
    BorrowedSpan(BorrowedSpanElement),
    /// `DiplomatWrite` writer. Not yet emitted; preserves prior behavior.
    Write,
    Unit,
    /// Owned `Box<[u8]>` return. Crosses the raw FFI boundary as the
    /// `DiplomatOwnedSliceU8` `(ptr, len)` struct (returned by value, not
    /// behind a pointer); the idiomatic surface wraps it in `RustVec` for
    /// scoped zero-copy access or an explicit managed clone.
    OwnedByteSlice,
}

impl Display for DotnetReturnType {
    /// Writes the bare C# type name (e.g. `byte`, `Color`, `Point2D`, `void`).
    /// Used directly in idiomatic method signatures and as the prefix in
    /// raw externs (which append `*` for opaque).
    ///
    /// Struct returns inside the `Raw.<Name>` partial-struct resolve to the
    /// enclosing type via C# name lookup — no explicit `Raw.` prefix needed.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Primitive(p) => write!(f, "{p}"),
            Self::Opaque(name) | Self::Struct(name) | Self::Enum(name) => write!(f, "{name}"),
            Self::BorrowedSpan(elem) => {
                write!(f, "DiplomatBorrowedSpan<{}>", elem.element_type())
            }
            // Both render as the C# keyword `void` in raw externs. The
            // idiomatic signature spells `Write` methods as `string`
            // instead (see `idiomatic_signature_return_type`) — the writer
            // is allocated and consumed internally, so `DiplomatWrite`
            // never appears on the public API.
            Self::Write | Self::Unit => write!(f, "void"),
            // The raw shape (a by-value struct, not a pointer) — same
            // spelling for both `raw()` and the union-field type. The
            // idiomatic signature spells this as `RustVec` instead (see
            // `idiomatic_signature_return_type`).
            Self::OwnedByteSlice => write!(f, "DiplomatOwnedSliceU8"),
        }
    }
}

impl DotnetReturnType {
    /// Bare name + `*` for opaque, bare name otherwise. The "raw FFI
    /// surface" form — what the type looks like at the C ABI boundary.
    ///
    /// Use this where the C# extern declares the return type, where a
    /// union arm declares an opaque-payload field, or where the idiomatic
    /// body binds the raw result (`Raw.{{ x.raw() }} result = ...`).
    /// Templates avoid carrying the inline `{% if is_opaque() %}*{% endif %}`
    /// micro-conditional.
    pub(super) fn raw(&self) -> String {
        match self {
            Self::Opaque(_) => format!("{self}*"),
            // A borrowed span crosses the wire as the same struct-by-value
            // shape used for input slices — not `DiplomatBorrowedSpan<T>`,
            // which only exists on the idiomatic side.
            Self::BorrowedSpan(elem) => elem.wire_struct().to_string(),
            _ => self.to_string(),
        }
    }

    pub(super) fn is_opaque(&self) -> bool {
        matches!(self, Self::Opaque(_))
    }

    pub(super) fn is_void(&self) -> bool {
        // Both `Unit` (no return) and `Write` (writer-out-param) have no
        // value in the success arm of a Result struct — neither belongs
        // in the ok union slot. Display is also `void` for both.
        matches!(self, Self::Unit | Self::Write)
    }

    /// True for `DiplomatWrite` returns. The idiomatic wrapper renders
    /// these as `string`-returning methods (auto-allocates writer);
    /// the raw extern declares them as `void` + writer-pointer param.
    pub(super) fn is_write(&self) -> bool {
        matches!(self, Self::Write)
    }

    pub(super) fn is_bool(&self) -> bool {
        matches!(self, Self::Primitive(DotnetPrimitives::Bool))
    }

    /// True for an owned `Box<[u8]>` return. The idiomatic wrapper renders
    /// these as `RustVec`-returning methods; the raw extern returns the
    /// `DiplomatOwnedSliceU8` `(ptr, len)` struct by value.
    pub(super) fn is_owned_byte_slice(&self) -> bool {
        matches!(self, Self::OwnedByteSlice)
    }

    /// C# type stored for this arm inside a result/option
    /// `[StructLayout(LayoutKind.Explicit)]` union. A `bool` is stored as a
    /// blittable `byte`: a `[MarshalAs(U1)] bool` overlapping a pointer arm
    /// at the same `FieldOffset` makes the union non-blittable and can throw
    /// `TypeLoadException` at first use. Everything else uses the raw
    /// spelling. Pairs with [`Self::read_union_field`].
    pub(super) fn union_field_type(&self) -> String {
        if self.is_bool() {
            "byte".to_string()
        } else {
            self.raw()
        }
    }

    /// Read this arm back out of the union field expression `expr` as its
    /// idiomatic value: `bool` arms are stored as `byte` (see
    /// [`Self::union_field_type`]) and converted with `!= 0`; everything else
    /// is the field unchanged.
    pub(super) fn read_union_field(&self, expr: &str) -> String {
        if self.is_bool() {
            format!("{expr} != 0")
        } else {
            expr.to_string()
        }
    }

    pub(super) fn write_union_field(&self, expr: &str) -> String {
        if self.is_bool() {
            format!("{expr} ? (byte)1 : (byte)0")
        } else {
            expr.to_string()
        }
    }

    /// PascalCase token for embedding in generated *type names* (result /
    /// option helper structs). Distinct from [`Display`], which renders the
    /// C# type and spells `Unit` / `Write` as the lowercase keyword `void` —
    /// fine in a signature, but it yields awkwardly-cased names like
    /// `DiplomatResultvoidUnit` when concatenated into an identifier. Likewise
    /// primitives render lowercase (`int`, `double`) via `Display`, so they go
    /// through [`DotnetPrimitives::name_token`] for a PascalCase spelling.
    pub(super) fn name_token(&self) -> String {
        match self {
            Self::Unit | Self::Write => "Void".to_string(),
            Self::Primitive(p) => p.name_token().to_string(),
            Self::BorrowedSpan(elem) => format!("BorrowedSpan{}", elem.name_token()),
            _ => self.to_string(),
        }
    }

    fn opaque_edges_args(dependencies: &[String], pins: &[String]) -> String {
        let edges: Vec<String> = dependencies
            .iter()
            .cloned()
            .chain(pins.iter().cloned())
            .collect();
        if edges.is_empty() {
            String::new()
        } else {
            format!(", {}", edges.join(", "))
        }
    }

    /// Build the C# expression that wraps a raw opaque pointer. An owned
    /// return uses the owning constructor; a borrowed return uses the
    /// `Borrowed` factory so the wrapper never frees Rust's pointer. The
    /// caller decides which via [`Ownership`] — no `owned` flag leaks into the
    /// generated arguments.
    ///
    /// `dependencies` and `pins` both become managed lifetime edges on the
    /// resource handle.
    fn opaque_construction(
        name: &str,
        raw_expr: &RawExpr,
        dependencies: &[String],
        pins: &[String],
        ownership: Ownership,
    ) -> String {
        let edges = Self::opaque_edges_args(dependencies, pins);
        match ownership {
            Ownership::Owned => format!("new {name}({raw_expr}{edges})"),
            // `new {name}(...)` (not `{name}.Borrowed(...)`) so the type
            // always resolves even when the wrapper has a same-named method.
            Ownership::Borrowed(hir::Mutability::Immutable) => {
                format!("new {name}({raw_expr}, WrapperKind.SharedView{edges})")
            }
            Ownership::Borrowed(hir::Mutability::Mutable) => {
                format!("new {name}({raw_expr}, WrapperKind.ExclusiveView{edges})")
            }
        }
    }

    /// Convert a raw FFI value expression into the public C# value
    /// expression for this return type.
    fn idiomatic_value_expr(
        &self,
        raw_expr: RawExpr,
        dependencies: &[String],
        pins: &[String],
        ownership: Ownership,
    ) -> String {
        match self {
            Self::Opaque(name) => {
                Self::opaque_construction(name, &raw_expr, dependencies, pins, ownership)
            }
            Self::Struct(name) => format!("{name}.FromFFI({raw_expr})"),
            // Rust still owns this memory. The span wrapper validates its
            // source-handle edges before each access.
            Self::BorrowedSpan(elem) => {
                debug_assert!(
                    pins.is_empty(),
                    "a borrowed-span return never has pins of its own"
                );
                format!(
                    "new DiplomatBorrowedSpan<{}>({raw_expr}.Ptr, {raw_expr}.Len, {})",
                    elem.element_type(),
                    dependencies_array_expr(dependencies)
                )
            }
            Self::Unit | Self::Write => String::new(),
            Self::Primitive(_) | Self::Enum(_) => raw_expr.to_string(),
            // The raw struct's fields are named to match `DiplomatSliceU8`
            // (`Ptr` / `Len`) — see the constructor in `RustVec.cs.jinja`.
            Self::OwnedByteSlice => format!("new RustVec({raw_expr}.Ptr, {raw_expr}.Len)"),
        }
    }

    fn option_none_expr(&self) -> String {
        match self {
            Self::Opaque(_) => "null".to_string(),
            Self::Unit | Self::Write => unreachable!("unit/write options are rejected earlier"),
            // `RustVec` is a class — None is a null reference, same as opaque Option.
            Self::OwnedByteSlice => "null".to_string(),
            Self::BorrowedSpan(_) => {
                unreachable!("Option-wrapped borrowed-span returns are rejected earlier")
            }
            Self::Primitive(_) | Self::Struct(_) | Self::Enum(_) => format!("({self}?)null"),
        }
    }

    fn tagged_option_expr(
        &self,
        option_expr: RawExpr,
        dependencies: &[String],
        pins: &[String],
        ownership: Ownership,
    ) -> String {
        format!(
            "{} ? {} : {}",
            option_expr.is_some_expr(),
            self.idiomatic_value_expr(option_expr.option_value(), dependencies, pins, ownership),
            self.option_none_expr()
        )
    }

    fn nullable_pointer_option_expr(
        &self,
        raw_expr: RawExpr,
        dependencies: &[String],
        pins: &[String],
        ownership: Ownership,
    ) -> String {
        match self {
            Self::Opaque(name) => format!(
                "{raw_expr} == null ? null : {}",
                Self::opaque_construction(name, &raw_expr, dependencies, pins, ownership)
            ),
            _ => unreachable!("nullable pointer options only lower from opaque returns"),
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Inputs
// ─────────────────────────────────────────────────────────────────────────────

/// A parameter's two C# names. The raw P/Invoke always uses the Rust name; the
/// idiomatic body uses `value` when the method is a property setter.
pub(super) struct ParamNames {
    pub(super) raw: String,
    pub(super) local: String,
}

/// One HIR input (param or self) lowered to the three rendered surfaces.
///
/// Self produces an empty `idiomatic_param` (since `this` is implicit) and
/// uses kind-specific call args (`"_inner"` for opaque, `"this.AsFFI()"` for
/// struct).
#[derive(Debug, Default)]
struct InputLowering {
    /// C# decl for the raw `[DllImport]` extern: `"Color* handle"`, `"byte v"`.
    raw_param: String,
    /// C# decl for the idiomatic wrapper signature: `"Color name"`, `"byte v"`.
    /// Empty for self — `this` is implicit.
    idiomatic_param: String,
    /// Expression passed to the raw call from the idiomatic body:
    /// `"selfLease!.Ptr"` for self, `"nameLease!.Ptr"` for an opaque
    /// param, `"v"` for a primitive.
    raw_call_arg: String,
    validation_statement: Option<String>,
    borrow_declaration: Option<String>,
    borrow_statement: Option<String>,
    borrow_lease: Option<OpaqueBorrowLease>,

    /// Statements that must run calling into the raw layer — e.g. the DiplomatStr
    fix_statement: Option<String>,

    /// For inputs that need to convert from string to pointer, basically the DiplomatStr only
    to_bytes_statement: Option<String>,

    /// What this param would present as if the method is a property setter:
    /// which marshal was chosen, and whether the value can be null. `None` for a
    /// shape that cannot be a property at all (a callback).
    accessor_value: Option<AccessorValue>,

    /// The `public delegate` a callback with span parameters declares in the
    /// owning type, since `Action`/`Func` cannot take a `ReadOnlySpan<T>`.
    callback_delegate: Option<CallbackDelegate>,

    /// Wrapper to `GC.KeepAlive` after the raw call — else the GC may free its
    /// pointer mid-call. `Some` for opaque self/params, `None` otherwise.
    keep_alive_target: Option<String>,

    /// `Some` for a `ReadOnlyMemory` param the output borrows — pin statements
    /// and the keep-alive edge both derive from it.
    borrowed_slice_pin: Option<SlicePin>,

    /// `Some` for a callback parameter. Carries the guarded binding name and
    /// `Create(...)` expression so pre-entry failures free allocated handles.
    callback_binding: Option<CallbackBinding>,

    /// `Some` for an `impl Trait` parameter. Allocated into `local_name` inside
    /// a rollback guard and freed on pre-entry P/Invoke binding failure so no
    /// `GCHandle` leaks.
    trait_binding: Option<TraitBinding>,
}

#[derive(Debug, Clone)]
pub(super) struct CallbackBinding {
    pub(super) local_name: String,
    pub(super) create_expr: String,
}

#[derive(Debug, Clone)]
pub(super) struct TraitBinding {
    pub(super) local_name: String,
    pub(super) stem: String,
    pub(super) create_expr: String,
}

#[derive(Debug, Clone)]
pub(super) struct CallbackDelegate {
    pub(super) name: String,
    pub(super) declaration: String,
}

#[derive(Debug, Clone)]
struct OpaqueBorrowLease {
    source: String,
    lease_expr: String,
}

#[derive(Debug)]
struct StoredBorrow {
    holder: String,
    source: String,
    exclusive: bool,
}

struct StoredBorrowInput {
    name: String,
    lifetimes: Vec<hir::Lifetime>,
    opaque: Option<StoredBorrowOpaque>,
}

struct StoredBorrowOpaque {
    id: hir::OpaqueId,
    type_name: String,
    type_lifetimes: Vec<hir::Lifetime>,
    reference_lifetime: Option<hir::Lifetime>,
    static_reference: bool,
    exclusive: bool,
    manually_disposable: bool,
}

/// Which opaque types may point at which others, through a stored argument or a returned
/// value that borrows one.
pub(super) type StoreGraph = BTreeMap<hir::OpaqueId, BTreeSet<hir::OpaqueId>>;

fn storable(method: &Method, holder: &StoredBorrowOpaque) -> BTreeSet<hir::Lifetime> {
    holder
        .type_lifetimes
        .iter()
        .flat_map(|lt| method.lifetime_env.all_longer_lifetimes(lt))
        .collect()
}

/// Rust can keep a borrowed argument inside another argument without saying so in the
/// return type: `fn store(&'a self, target: &'a Target)` on `Holder<'a>`. The signature
/// only allows it when one of the argument's lifetimes outlives a lifetime the holder's
/// type is generic over, so that is the test. It can't tell whether the body really
/// stores it, so it assumes it does. Returns `(holder, source)` index pairs.
fn stored_pairs(method: &Method, inputs: &[StoredBorrowInput]) -> Vec<(usize, usize)> {
    let mut pairs = Vec::new();
    for (h, holder) in inputs.iter().enumerate() {
        let Some(holder_opaque) = &holder.opaque else {
            continue;
        };
        let storable = storable(method, holder_opaque);
        for (s, source) in inputs.iter().enumerate() {
            if s != h && source.lifetimes.iter().any(|lt| storable.contains(lt)) {
                pairs.push((h, s));
            }
        }
    }
    pairs
}

fn reaches(graph: &StoreGraph, from: hir::OpaqueId, to: hir::OpaqueId) -> bool {
    let mut visited = BTreeSet::new();
    let mut pending = vec![from];
    while let Some(current) = pending.pop() {
        if current == to {
            return true;
        }
        if visited.insert(current) {
            pending.extend(graph.get(&current).into_iter().flatten().copied());
        }
    }
    false
}

/// A borrowed slice param pinned for the returned wrapper's lifetime: the
/// C# argument name and the local holding its `DiplomatPinnedMemory`.
#[derive(Debug, Clone)]
pub(super) struct SlicePin {
    arg_name: String,
    pin_local: String,
}

/// Which output arm keep-alive edges are computed for. Only the Ok arm may
/// root pins: a thrown exception has no owner to ever unpin the input buffer.
enum OutputArm<'a> {
    Ok(&'a [SlicePin]),
    Err,
}

impl OutputArm<'_> {
    fn what(&self) -> &'static str {
        match self {
            Self::Ok(_) => "return value",
            Self::Err => "error return",
        }
    }

    fn pin_for(&self, param_name: &str) -> Option<&SlicePin> {
        match self {
            Self::Ok(pins) => pins.iter().find(|pin| pin.arg_name == param_name),
            Self::Err => None,
        }
    }
}

/// All of a method's inputs, joined for template substitution.
///
/// Self's quirks (empty idiomatic decl, kind-specific call arg) are absorbed
/// by the builder — the finished aggregate has no "self is special" surface.
#[derive(Debug, Default, Clone)]
pub(super) struct DotnetInputs {
    /// Raw `[DllImport]` decl: `"Color* handle, byte value"`.
    pub(super) raw_params: String,
    /// Idiomatic wrapper decl (no self): `"byte value"`.
    pub(super) idiomatic_params: String,
    /// Raw call args from the idiomatic body: `"_inner, value"`.
    pub(super) raw_call_args: String,
    pub(super) validation_statements: Vec<String>,
    pub(super) borrow_declarations: Vec<String>,
    pub(super) borrow_statements: Vec<String>,
    pub(super) borrow_release_statements: Vec<String>,
    borrow_leases: Vec<OpaqueBorrowLease>,
    pub(super) fix_statements: Vec<String>,
    pub(super) to_bytes_statements: Vec<String>,
    /// Delegate declarations this method's callbacks need in the owning type.
    pub(super) callback_delegates: Vec<CallbackDelegate>,
    /// The value a setter assigns, i.e. what its property exposes. `None` for
    /// every method that is not a setter.
    pub(super) setter_value: Option<AccessorValue>,
    /// Keep-alive targets (opaque self + params), in raw-call arg order.
    pub(super) keep_alive_targets: Vec<String>,
    /// Pinned borrowed-slice params, in declaration order.
    pub(super) borrowed_slice_pins: Vec<SlicePin>,
    /// Guarded callback bindings (populated for every callback parameter).
    pub(super) callback_bindings: Vec<CallbackBinding>,
    /// Guarded trait bindings (populated for every `impl Trait` parameter).
    pub(super) trait_bindings: Vec<TraitBinding>,
    /// Local variable name for capturing the raw call return value (`result`,
    /// or `result2` if a parameter is already named `result`).
    pub(super) result_local: String,
}

impl DotnetInputs {
    pub(super) fn has_guarded_handles(&self) -> bool {
        !self.callback_bindings.is_empty() || !self.trait_bindings.is_empty()
    }

    pub(super) fn pre_entry_failure_expr(&self) -> &'static str {
        if !self.callback_bindings.is_empty() {
            "DiplomatCallback.IsPreEntryFailure(_diplomatEx)"
        } else {
            "DiplomatTraitRuntime.IsPreEntryFailure(_diplomatEx)"
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Return lowering — one struct out, two fields, no special-case predicates
// ─────────────────────────────────────────────────────────────────────────────

/// One method's lowered return — `return_type` is always present;
/// `error_info` is `Some` iff the Rust side returns `Result<T, E>` with a
/// concrete error type; `option_info` is `Some` iff the success value is
/// wrapped in `Option<T>`. `error_info` and `option_info` are NOT mutually
/// exclusive: `Result<Option<Box<T>>, E>` populates both (see `MethodInfo`).
/// Consumers pattern-match these Option fields directly; no separate
/// is_fallible / is_optional predicates exist.
pub(super) struct ReturnLowering {
    pub(super) return_type: DotnetReturnType,
    pub(super) error_info: Option<ErrorInfo>,
    pub(super) option_info: Option<OptionInfo>,
    pub(super) ownership: Ownership,
}

// ─────────────────────────────────────────────────────────────────────────────
// Method info
// ─────────────────────────────────────────────────────────────────────────────

/// Pre-processed view of a single HIR `Method`. Carries both raw-layer and
/// idiomatic-layer render data — templates pick the side they want.
///
/// TODO(dotnet): Model Rust lifetime relationships on the public C# surface.
/// Borrowed inputs are call-scoped. Borrowed opaque returns use non-owning
/// handles and keep-alive edges. An owned opaque success return borrowing a
/// `&[u8]`/`&[u32]` param pins that param via `ReadOnlyMemory` +
/// `DiplomatPinnedMemory` and roots the pin as an edge; borrowed errors and
/// other slice/string borrow positions are still rejected.
#[derive(Clone)]
pub(super) struct MethodInfo<'ctx> {
    /// `extern "C"` symbol name (e.g. `Color_brightness`).
    pub(super) abi_name: &'ctx str,
    /// C# method name (PascalCase, e.g. `Brightness`).
    pub(super) name: String,
    /// `"static "` for static methods, `""` for instance. Renders directly
    /// before the return type in the idiomatic method declaration.
    pub(super) static_kw: &'static str,
    pub(super) inputs: DotnetInputs,
    pub(super) return_type: DotnetReturnType,
    pub(super) lifetime_warning: bool,
    /// Direct opaque-param/`this` borrow edges moved into the returned handle.
    /// The edge keeps the source handle reachable without adding native
    /// ownership. Each entry is the generated edge expression.
    pub(super) keep_alive_sources: Vec<String>,
    /// This return's own pinned input buffers (`&[u8]`/`&[u32]`/
    /// `&DiplomatStr`/`&DiplomatStr16` params rooted as `DiplomatPinnedMemory`)
    /// — unrelated to `keep_alive_sources`: these are threaded straight
    /// into this return's own handle (see `RustHandle.cs.jinja`) and unpinned
    /// right after its own Rust destructor actually runs, never shared with
    /// another wrapper.
    pub(super) keep_alive_pins: Vec<String>,
    /// Same idea as `keep_alive_sources` but for the thrown exception
    /// when the error type carries non-static lifetimes — routed through the
    /// inner error opaque's own managed edge state (see `DotnetErrorType::exception_inner_expr`)
    /// rather than a separate array on the exception class itself. Pins never
    /// apply to the error arm (an exception has no unpin path), so this is
    /// always a pure dependency list.
    pub(super) error_keep_alive_sources: Vec<String>,
    /// Statements that move an exclusively borrowed argument's lease into the
    /// argument Rust may store it in.
    pub(super) retain_statements: Vec<String>,
    /// `Borrowed` for a borrowed opaque return — the wrapper is built
    /// non-owning so it never frees a pointer Rust still owns.
    pub(super) ownership: Ownership,
    /// `Some` iff this method returns `Result<T, E>` with a concrete `E`.
    /// Templates branch on `{% if let Some(info) = method.error_info %}` —
    /// no separate `is_fallible()` predicate needed.
    pub(super) error_info: Option<ErrorInfo>,
    /// `Some` iff this method's return is wrapped in `Option<T>`. Templates
    /// branch on `{% if let Some(opt) = method.option_info %}` to render the
    /// nullable C# return type + null/IsSome check.
    ///
    /// NOT mutually exclusive with `error_info`: `Result<Option<Box<T>>, E>`
    /// populates both — the error arm throws, and the success arm is a
    /// nullable pointer. `method_body.cs.jinja` handles that combination
    /// (the `error_info` branch checks `option_info` after `result.IsOk`).
    pub(super) option_info: Option<OptionInfo>,
}

/// The doc comments a member carries. Assembled here rather than in the
/// templates because a property is two methods in one member: it has to union
/// what both accessors would have documented, and say each thing once.
#[derive(Debug, Default, Clone)]
pub(super) struct MemberDocs {
    pub(super) exception_names: Vec<String>,
    /// Set when the member hands back a Rust-allocated opaque.
    pub(super) returns_opaque: Option<String>,
    pub(super) lifetime: Option<LifetimeNote>,
}

/// The lifetime remark, with the pin note nested inside it the same way the
/// template renders them — a pinned input is only ever worth mentioning as part
/// of the borrow story.
#[derive(Debug, Clone)]
pub(super) struct LifetimeNote {
    /// Always false for an accessor: pinning needs the *return* to borrow a
    /// slice parameter, and a setter returns unit while a getter takes none.
    pub(super) pinned_inputs: bool,
}

impl MemberDocs {
    pub(super) fn for_method(method: &MethodInfo<'_>) -> Self {
        Self {
            exception_names: method
                .error_info
                .iter()
                .map(|info| info.exception_name.clone())
                .collect(),
            returns_opaque: match &method.return_type {
                DotnetReturnType::Opaque(name) => Some(name.clone()),
                _ => None,
            },
            lifetime: method.lifetime_warning.then(|| LifetimeNote {
                pinned_inputs: method.has_pinned_inputs(),
            }),
        }
    }

    /// Union of both accessors' docs. Two accessors sharing an error type would
    /// otherwise document the same exception twice on one member.
    pub(super) fn for_accessors(
        getter: Option<&MethodInfo<'_>>,
        setter: Option<&MethodInfo<'_>>,
    ) -> Self {
        let mut docs = Self::default();
        for accessor in getter.into_iter().chain(setter) {
            let one = Self::for_method(accessor);
            for name in one.exception_names {
                if !docs.exception_names.contains(&name) {
                    docs.exception_names.push(name);
                }
            }
            docs.returns_opaque = docs.returns_opaque.or(one.returns_opaque);
            if let Some(note) = one.lifetime {
                docs.lifetime
                    .get_or_insert(LifetimeNote {
                        pinned_inputs: false,
                    })
                    .pinned_inputs |= note.pinned_inputs;
            }
        }
        docs
    }
}

impl MethodInfo<'_> {
    pub(super) fn docs(&self) -> MemberDocs {
        MemberDocs::for_method(self)
    }

    /// True for methods with a `self` receiver. Drives the disposed-check
    /// emission in `opaque.impl.cs.jinja` (every opaque instance method
    /// must validate `_inner` before calling into the raw layer).
    pub(super) fn is_instance(&self) -> bool {
        self.static_kw.is_empty()
    }

    /// Base indent for the method body — every body line in
    /// `method_body.cs.jinja` is prefixed with this. The canonical
    /// position inside `unsafe { ... }` inside a class method is
    /// 12 spaces; the borrow `try / finally`, pin `try { ... }`, and
    /// `fixed (...) { ... }` wraps each add 4 spaces so the body reads as
    /// nested rather than flush with the wrapping line.
    ///
    /// `extra` is the caller's own nesting, as literal spaces: empty inside a
    /// method, one level inside a property accessor, which sits a block deeper.
    pub(super) fn body_indent(&self, extra: &str) -> String {
        let mut base = match (
            self.inputs.borrowed_slice_pins.is_empty(),
            self.inputs.fix_statements.is_empty(),
        ) {
            (true, true) => 12,
            (false, false) => 20,
            _ => 16,
        };
        if !self.inputs.borrow_statements.is_empty() {
            base += 4;
        }
        format!("{extra}{}", " ".repeat(base))
    }

    /// Indent for the `fixed (...)` lines — one level deeper when they sit
    /// inside the pin `try { ... }` block.
    pub(super) fn fix_indent(&self, extra: &str) -> String {
        let mut base = if self.inputs.borrowed_slice_pins.is_empty() {
            12
        } else {
            16
        };
        if !self.inputs.borrow_statements.is_empty() {
            base += 4;
        }
        format!("{extra}{}", " ".repeat(base))
    }

    pub(super) fn borrow_body_indent(&self, extra: &str) -> String {
        let base = if self.inputs.borrow_statements.is_empty() {
            12
        } else {
            16
        };
        format!("{extra}{}", " ".repeat(base))
    }

    /// True when the convenience write overload would emit a
    /// `public string ToString()` that exactly matches the signature of
    /// `object.ToString()`. The C# compiler warns (CS0114) on
    /// signature-matching hides that aren't explicitly `override` or
    /// `new`; treating it as `override` matches author intent (Rust's
    /// `to_string` is meant to be THE stringifier) and silences the
    /// warning. Treating it as `override` matches author intent (Rust's
    /// `to_string` is meant to be THE stringifier) and silences the warning.
    pub(super) fn is_to_string_override(&self) -> bool {
        self.is_instance() && self.name == "ToString" && self.inputs.idiomatic_params.is_empty()
    }

    /// C# fragment for the idiomatic method signature's return type —
    /// `Color` for plain returns, `Color?` for `Option<T>` returns. The
    /// `?` suffix tells C# 8+ "this might be null" and triggers
    /// `Nullable<T>` for value types.
    pub(super) fn idiomatic_return_type(&self) -> String {
        if self.option_info.is_some() {
            format!("{}?", self.return_type)
        } else {
            self.return_type.to_string()
        }
    }

    /// Idiomatic return type as it appears in the generated method
    /// signature. `Write` methods surface as `string`: the writer is
    /// allocated, filled, and disposed inside the generated body, so the
    /// low-level `DiplomatWrite` is never exposed on the public API.
    /// Everything else defers to [`Self::idiomatic_return_type`].
    pub(super) fn idiomatic_signature_return_type(&self) -> String {
        if self.return_type.is_write() {
            "string".to_string()
        } else if self.return_type.is_owned_byte_slice() {
            if self.option_info.is_some() {
                "RustVec?".to_string()
            } else {
                "RustVec".to_string()
            }
        } else {
            self.idiomatic_return_type()
        }
    }

    /// Raw `[DllImport]` extern param list. For `DiplomatWrite` returns,
    /// the writer pointer is an implicit trailing parameter not present
    /// in the Rust signature's user-facing params — appended here so the
    /// raw template doesn't have to know about it.
    pub(super) fn raw_params_with_writer(&self) -> String {
        if !self.return_type.is_write() {
            return self.inputs.raw_params.clone();
        }
        if self.inputs.raw_params.is_empty() {
            "DiplomatWrite* writeable".to_string()
        } else {
            format!("{}, DiplomatWrite* writeable", self.inputs.raw_params)
        }
    }

    /// Raw call arg list. Mirror of `raw_params_with_writer`: appends
    /// `&writeable` for `DiplomatWrite` returns so the idiomatic body's
    /// raw-call line doesn't have to special-case it.
    pub(super) fn raw_call_args_with_writer(&self) -> String {
        if !self.return_type.is_write() {
            return self.inputs.raw_call_args.clone();
        }
        if self.inputs.raw_call_args.is_empty() {
            "&writeable".to_string()
        } else {
            format!("{}, &writeable", self.inputs.raw_call_args)
        }
    }

    pub(super) fn raw_call_expr(&self, owner_name: &str) -> String {
        format!(
            "Raw.{owner_name}.{}({})",
            self.name, self.inputs.raw_call_args
        )
    }

    pub(super) fn raw_call_statement(&self, owner_name: &str) -> String {
        format!("{};", self.raw_call_expr(owner_name))
    }

    pub(super) fn direct_raw_return_statement(&self, owner_name: &str) -> String {
        format!("return {};", self.raw_call_expr(owner_name))
    }

    /// True if any opaque pointer crosses the raw call — then a direct
    /// `return Raw...(...)` must capture-then-return so the keep-alive runs.
    pub(super) fn has_keep_alive(&self) -> bool {
        !self.inputs.keep_alive_targets.is_empty() || !self.retain_statements.is_empty()
    }

    /// `GC.KeepAlive(x);` lines to emit after the raw call, one per opaque
    /// wrapper. Empty when none cross the boundary.
    pub(super) fn keep_alive_statements(&self) -> Vec<String> {
        self.inputs
            .keep_alive_targets
            .iter()
            .map(|target| format!("GC.KeepAlive({target});"))
            .chain(self.retain_statements.iter().cloned())
            .collect()
    }

    /// Pin locals are declared nullable before the `try` so the `catch` can
    /// dispose whatever was successfully pinned.
    pub(super) fn pin_declaration_statements(&self) -> Vec<String> {
        self.inputs
            .borrowed_slice_pins
            .iter()
            .map(|pin| format!("DiplomatPinnedMemory? {} = null;", pin.pin_local))
            .collect()
    }

    /// Pinning happens inside the `try` — anything thrown after the first
    /// successful `Pin` funnels through the catch's dispose-and-rethrow.
    pub(super) fn pin_assignment_statements(&self) -> Vec<String> {
        self.inputs
            .borrowed_slice_pins
            .iter()
            .map(|pin| {
                format!(
                    "{} = DiplomatPinnedMemory.Pin({});",
                    pin.pin_local, pin.arg_name
                )
            })
            .collect()
    }

    /// `{pin}?.Dispose();` per pinned borrowed slice, for the `catch` arm —
    /// no wrapper exists yet to own (and later unpin) the holder there.
    pub(super) fn pin_dispose_statements(&self) -> Vec<String> {
        self.inputs
            .borrowed_slice_pins
            .iter()
            .map(|pin| format!("{}?.Dispose();", pin.pin_local))
            .collect()
    }

    pub(super) fn has_pinned_inputs(&self) -> bool {
        !self.inputs.borrowed_slice_pins.is_empty()
    }

    /// True if this method returns a `DiplomatBorrowedSpan<T>` — used to
    /// gate emitting that helper type only when a run actually needs it
    /// (mirrors `has_pinned_inputs` gating `DiplomatPinnedMemory`).
    pub(super) fn returns_borrowed_span(&self) -> bool {
        matches!(self.return_type, DotnetReturnType::BorrowedSpan(_))
    }

    pub(super) fn can_return_raw_call_directly(&self) -> bool {
        // Only shapes whose raw value already IS the public value. A
        // `BorrowedSpan` return does not qualify even though its wire struct
        // needs no `Raw.` prefix: the raw call yields `DiplomatSliceU8`, and
        // the public type is `DiplomatBorrowedSpan<T>` — returning the raw
        // call directly is uncompilable C# (CS0029).
        self.option_info.is_none()
            && matches!(
                self.return_type,
                DotnetReturnType::Primitive(_) | DotnetReturnType::Enum(_)
            )
    }

    pub(super) fn raw_result_type_decl(&self) -> String {
        if let Some(err) = &self.error_info {
            return format!("Raw.{}", err.raw_return_type);
        }
        if let Some(opt) = self
            .option_info
            .as_ref()
            .and_then(|o| o.raw_option_type.as_ref())
        {
            return format!("Raw.{opt}");
        }
        match &self.return_type {
            DotnetReturnType::Primitive(_)
            | DotnetReturnType::Enum(_)
            | DotnetReturnType::OwnedByteSlice
            | DotnetReturnType::BorrowedSpan(_) => self.return_type.raw(),
            DotnetReturnType::Opaque(_) | DotnetReturnType::Struct(_) => {
                format!("Raw.{}", self.return_type.raw())
            }
            DotnetReturnType::Unit | DotnetReturnType::Write => {
                unreachable!("raw_result_type_decl called on a void method")
            }
        }
    }

    pub(super) fn success_result_declaration(&self, owner_name: &str) -> String {
        let raw_call = self.raw_call_expr(owner_name);
        let uses_tagged_option = self
            .option_info
            .as_ref()
            .and_then(|option| option.raw_option_type.as_ref())
            .is_some();
        // `var`, not `Raw.<T>`: primitive/enum returns have no `Raw.` mirror,
        // so capturing the result for the keep-alive case stays valid C#.
        // `DiplomatOwnedSliceU8` and the `BorrowedSpan` wire structs
        // (`DiplomatSliceU8`/U16/U32) are runtime helper types in
        // `{namespace}.Diplomat`, not per-type `Raw.` mirrors, so they take
        // the same `var` path.
        if uses_tagged_option
            || self.can_return_raw_call_directly()
            || self.return_type.is_owned_byte_slice()
            || matches!(self.return_type, DotnetReturnType::BorrowedSpan(_))
        {
            format!("var {} = {raw_call};", self.inputs.result_local)
        } else {
            format!(
                "Raw.{} {} = {raw_call};",
                self.return_type.raw(),
                self.inputs.result_local
            )
        }
    }

    pub(super) fn result_ok_return_statement(&self) -> String {
        self.success_return_statement(RawExpr::local_ok(&self.inputs.result_local))
    }

    pub(super) fn result_return_statement(&self) -> String {
        self.success_return_statement(RawExpr::local(&self.inputs.result_local))
    }

    /// Full public return statement for a raw success expression. This keeps
    /// nullable option, opaque wrapping, and struct bridging out of the C#
    /// control-flow template. `dependencies` are moved directly, right at
    /// this construction site — never through a pre-call transaction.
    pub(super) fn success_return_statement<R>(&self, raw_expr: R) -> String
    where
        R: TryInto<RawExpr>,
        R::Error: Display,
    {
        let raw_expr = raw_expr.try_into().unwrap_or_else(|err| panic!("{err}"));
        let dependencies = self.keep_alive_sources.as_slice();
        let pins = self.keep_alive_pins.as_slice();
        let ownership = self.ownership;

        if let Some(option_info) = &self.option_info {
            let expr = if option_info.raw_option_type.is_some() {
                self.return_type
                    .tagged_option_expr(raw_expr, dependencies, pins, ownership)
            } else {
                self.return_type.nullable_pointer_option_expr(
                    raw_expr,
                    dependencies,
                    pins,
                    ownership,
                )
            };
            return format!("return {expr};");
        }

        if self.return_type.is_void() {
            "return;".to_string()
        } else {
            format!(
                "return {};",
                self.return_type
                    .idiomatic_value_expr(raw_expr, dependencies, pins, ownership)
            )
        }
    }

    /// The `throw new …(result.Err, …);` statement for the error arm, with
    /// `error_keep_alive_sources` moved directly, right at the inner error
    /// opaque's own construction, so its source(s) stay alive for at least as
    /// long as the error opaque itself does.
    pub(super) fn error_throw_statement(&self) -> String {
        let info = self
            .error_info
            .as_ref()
            .expect("error_throw_statement called on a non-fallible method");
        info.throw_statement_with_edges(
            RawExpr::local_err(&self.inputs.result_local),
            &self.error_keep_alive_sources,
        )
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Per-method builders
// ─────────────────────────────────────────────────────────────────────────────

/// The bits that differ between element types lowered by
/// [`ItemGenContext::lower_immutable_element_slice`] — bundled into one
/// struct so that function stays under clippy's argument-count limit.
/// `mutable_class` is only consulted for the plain (non-borrowed-by-return)
/// case — the borrowed-by-return case always rejects mutable slices before
/// it matters.
struct ImmutableElementShape<'a> {
    element: BorrowedSpanElement,
    ptr_type: &'a str,
    immutable_class: &'a str,
    mutable_class: &'a str,
}

/// One output type's keep-alive edges, split by release path: real
/// cross-wrapper managed source edges versus this-wrapper-only pin holders.
type OutputKeepAliveEdges = (Vec<String>, Vec<String>);

/// `borrowed_output_keep_alive_edges`'s full result: the success return
/// wrapper's two keep-alive groups, and the thrown exception's dependency
/// list.
struct KeepAliveResult {
    ok_dependencies: Vec<String>,
    ok_pins: Vec<String>,
    err_dependencies: Vec<String>,
}

impl<'ctx, 'tcx> ItemGenContext<'ctx, 'tcx> {
    /// Build a method's render view, plus its accessor role if it has one, or
    /// `None` if the method uses an HIR shape the backend can't lower yet (the
    /// diagnostic is recorded during lowering). Callers `filter_map` over this to
    /// skip unsupported methods.
    ///
    /// The accessor comes back beside the `MethodInfo` rather than inside it: it
    /// says where the method belongs, which is the caller's business, and no
    /// template ever needs it.
    pub(super) fn build_method_info(
        &self,
        method_context: StructMethodContext<'tcx>,
    ) -> Option<(Option<AccessorInfo>, MethodInfo<'tcx>)> {
        let method = method_context.method();
        // Refine the diagnostic context from `Type` to `Type::method` for
        // anything pushed while lowering this method. Restored on scope exit.
        let method_name = self.formatter.fmt_method_name(method).into_owned();
        let _guard = self.errors.set_context_method((&method.name).into());
        let static_kw = if method.param_self.is_some() {
            ""
        } else {
            "static "
        };
        let ReturnLowering {
            return_type,
            error_info,
            option_info,
            ownership,
        } = self.lower_return(&method.output)?;

        // One visitor pass classifies every param AND yields the borrow map,
        // so the pin<->edge name correlation holds by construction.
        let mut visitor = method.borrowing_param_visitor(self.tcx, false);
        if let Some(param_self) = method.param_self.as_ref() {
            visitor.visit_param(&param_self.ty.clone().into(), "this");
        }
        let param_borrows: Vec<(ParamNames, ParamBorrowInfo<'tcx>)> = method
            .params
            .iter()
            .map(|param| {
                // Format here so a Rust param named `this` becomes `@this` and
                // can't collide with the receiver sentinel "this".
                let raw_name = self
                    .formatter
                    .fmt_param_name(param.name.as_str())
                    .into_owned();
                // Only the idiomatic side is renamed; the raw P/Invoke keeps the
                // Rust name.
                let local_name = if method_context.is_setter() {
                    "value".to_string()
                } else {
                    raw_name.clone()
                };
                // Borrow edges are emitted in the idiomatic body, so they follow
                // the name that body uses.
                let borrow_info = visitor.visit_param(&param.ty, &local_name);
                (
                    ParamNames {
                        raw: raw_name,
                        local: local_name,
                    },
                    borrow_info,
                )
            })
            .collect();
        let manually_disposable_sources =
            self.manually_disposable_borrow_sources(method, &param_borrows);
        let exclusive_sources = self.exclusive_borrow_sources(method, &param_borrows);
        let borrow_map = visitor.borrow_map();
        let param_names: Vec<String> = param_borrows
            .iter()
            .map(|(names, _)| names.local.clone())
            .collect();
        let stored_inputs = self.stored_borrow_inputs(method, &param_names);

        let mut inputs = self.lower_inputs(method_context, param_borrows)?;

        // A null result would return before any wrapper is built, leaving the
        // pinned buffer with no owner to unpin it.
        if option_info.is_some() && !inputs.borrowed_slice_pins.is_empty() {
            self.errors.push_error(
                "[.NET backend] Option-wrapped return borrowing from a slice parameter is not \
                 supported: a null result would have no owner to unpin the input buffer."
                    .to_string(),
            );
            return None;
        }

        let accessor = self.accessor_info(method, &return_type, option_info.is_some(), &inputs);
        let KeepAliveResult {
            ok_dependencies,
            ok_pins: keep_alive_pins,
            err_dependencies,
        } = self.borrowed_output_keep_alive_edges(method, &inputs, &borrow_map, ownership)?;
        if self.reject_manually_disposable_borrows(
            &method_name,
            &manually_disposable_sources,
            &ok_dependencies,
            &err_dependencies,
        ) {
            return None;
        }
        if self.reject_undisposable_exclusive_borrows(
            &method_name,
            &method.output,
            ownership,
            &exclusive_sources,
            &ok_dependencies,
            &err_dependencies,
        ) {
            return None;
        }
        let stored_borrows = self.stored_borrows(method, &stored_inputs)?;
        let retain_statements = self.stored_borrow_statements(
            &mut inputs,
            &stored_borrows,
            &ok_dependencies,
            &err_dependencies,
        )?;
        let keep_alive_sources = self.borrow_dependencies(&inputs, ok_dependencies)?;
        let error_keep_alive_sources = self.borrow_dependencies(&inputs, err_dependencies)?;
        let lifetime_warning = !keep_alive_sources.is_empty() || !keep_alive_pins.is_empty();

        // A non-opaque, non-borrowed-span success return drops edges silently
        // in `idiomatic_value_expr` (no struct edge-plumbing yet) — would be
        // a use-after-free.
        if (!keep_alive_sources.is_empty() || !keep_alive_pins.is_empty())
            && !matches!(
                return_type,
                DotnetReturnType::Opaque(_) | DotnetReturnType::BorrowedSpan(_)
            )
        {
            self.errors.push_error(format!(
                "[.NET backend] return value of type `{return_type}` borrows from the receiver \
                 or an opaque parameter; keep-alive edges are only supported for opaque (`Box<T>`) \
                 and borrowed-span (`&str`/`&[T]`) returns today. Return an opaque or borrowed \
                 span, or disable this API for .NET."
            ));
            return None;
        }

        // `DiplomatBorrowedSpan<T>` carries its edges in its own constructor
        // the same way an opaque wrapper does, but wrapping it in
        // `Result`/`Option` hasn't been exercised end-to-end (the result/
        // option helper structs' union-field and none-value plumbing was
        // only ever built for opaque/primitive/struct/enum arms) — reject
        // rather than risk generating broken bridging code.
        if matches!(return_type, DotnetReturnType::BorrowedSpan(_))
            && (option_info.is_some() || error_info.is_some())
        {
            self.errors.push_error(
                "[.NET backend] wrapping a borrowed span return (`&str` / `&[T]`) in \
                 `Result`/`Option` is not yet supported — return it bare, or disable this \
                 API for .NET."
                    .to_string(),
            );
            return None;
        }

        if !error_keep_alive_sources.is_empty() {
            if let Some(error_info) = &error_info {
                if !error_info.error.can_carry_borrow_edges() {
                    self.errors.push_error(format!(
                        "[.NET backend] error value of type `{}` borrows from the receiver or an \
                         opaque parameter; keep-alive edges are only supported for opaque (`Box<E>`) \
                         errors today. Return an opaque error, make the error non-borrowing, or \
                         disable this API for .NET.",
                        error_info.error
                    ));
                    return None;
                }
            }
        }

        Some((
            accessor,
            MethodInfo {
                abi_name: method.abi_name.as_str(),
                name: method_name,
                static_kw,
                inputs,
                return_type,
                lifetime_warning,
                keep_alive_sources,
                keep_alive_pins,
                error_keep_alive_sources,
                retain_statements,
                ownership,
                error_info,
                option_info,
            },
        ))
    }

    fn stored_borrow_inputs(
        &self,
        method: &'tcx Method,
        names: &[String],
    ) -> Vec<StoredBorrowInput> {
        fn non_static(
            lifetimes: impl Iterator<Item = hir::MaybeStatic<hir::Lifetime>>,
        ) -> Vec<hir::Lifetime> {
            lifetimes
                .filter_map(|lt| match lt {
                    hir::MaybeStatic::NonStatic(lt) => Some(lt),
                    hir::MaybeStatic::Static => None,
                })
                .collect()
        }
        fn non_static_one(lt: hir::MaybeStatic<hir::Lifetime>) -> Option<hir::Lifetime> {
            match lt {
                hir::MaybeStatic::NonStatic(lt) => Some(lt),
                hir::MaybeStatic::Static => None,
            }
        }

        let mut inputs = Vec::new();
        if let Some(param_self) = method.param_self.as_ref() {
            let ty: hir::Type = param_self.ty.clone().into();
            let opaque = match &param_self.ty {
                hir::SelfType::Opaque(path) => Some(StoredBorrowOpaque {
                    id: path.tcx_id,
                    type_name: self.opaque_name_borrowed(path),
                    type_lifetimes: non_static(path.lifetimes.lifetimes()),
                    reference_lifetime: non_static_one(path.owner.lifetime),
                    static_reference: path.owner.lifetime == hir::MaybeStatic::Static,
                    exclusive: matches!(param_self.get_mutability(), hir::Mutability::Mutable),
                    manually_disposable: path.resolve(self.tcx).attrs.manually_disposable,
                }),
                _ => None,
            };
            inputs.push(StoredBorrowInput {
                name: "this".to_string(),
                lifetimes: non_static(ty.lifetimes()),
                opaque,
            });
        }

        for (param, name) in method.params.iter().zip(names) {
            let opaque = match &param.ty {
                hir::Type::Opaque(path) => Some(StoredBorrowOpaque {
                    id: path.tcx_id,
                    type_name: self.opaque_name_borrowed(path),
                    type_lifetimes: non_static(path.lifetimes.lifetimes()),
                    reference_lifetime: non_static_one(path.owner.lifetime),
                    static_reference: path.owner.lifetime == hir::MaybeStatic::Static,
                    exclusive: matches!(path.owner.mutability, hir::Mutability::Mutable),
                    manually_disposable: path.resolve(self.tcx).attrs.manually_disposable,
                }),
                _ => None,
            };
            inputs.push(StoredBorrowInput {
                name: name.clone(),
                lifetimes: non_static(param.ty.lifetimes()),
                opaque,
            });
        }

        inputs
    }

    /// Built once for the whole library, because a stored argument that can point back at
    /// its holder, directly or through other values, would make a cycle of lifetime edges.
    fn store_graph(&self) -> &StoreGraph {
        self.store_graph.get_or_init(|| {
            let mut graph = StoreGraph::new();
            let methods = self
                .tcx
                .all_types()
                .filter(|(_, ty)| !ty.attrs().disable)
                .flat_map(|(_, ty)| ty.methods())
                .chain(self.tcx.all_free_functions().map(|(_, f)| f));
            for method in methods {
                let names: Vec<String> = method
                    .params
                    .iter()
                    .map(|param| param.name.as_str().to_string())
                    .collect();
                let inputs = self.stored_borrow_inputs(method, &names);
                for (h, s) in stored_pairs(method, &inputs) {
                    if let (Some(holder), Some(source)) = (&inputs[h].opaque, &inputs[s].opaque) {
                        graph.entry(holder.id).or_default().insert(source.id);
                    }
                }

                let (success, error) = match &method.output {
                    hir::ReturnType::Infallible(success) | hir::ReturnType::Nullable(success) => {
                        (success, None)
                    }
                    hir::ReturnType::Fallible(success, error) => (success, error.as_ref()),
                };
                let mut outputs = Vec::new();
                if let hir::SuccessType::OutType(hir::Type::Opaque(path)) = success {
                    outputs.push(path.tcx_id);
                }
                if let Some(hir::Type::Opaque(path)) = error {
                    outputs.push(path.tcx_id);
                }
                if outputs.is_empty() {
                    continue;
                }
                let mut visitor = method.borrowing_param_visitor(self.tcx, false);
                let mut borrowed = Vec::new();
                if let Some(param_self) = method.param_self.as_ref() {
                    let info = visitor.visit_param(&param_self.ty.clone().into(), "this");
                    if let (hir::SelfType::Opaque(path), ParamBorrowInfo::BorrowedOpaque) =
                        (&param_self.ty, info)
                    {
                        borrowed.push(path.tcx_id);
                    }
                }
                for param in &method.params {
                    let info = visitor.visit_param(&param.ty, param.name.as_str());
                    if let (hir::Type::Opaque(path), ParamBorrowInfo::BorrowedOpaque) =
                        (&param.ty, info)
                    {
                        borrowed.push(path.tcx_id);
                    }
                }
                for output in outputs {
                    graph
                        .entry(output)
                        .or_default()
                        .extend(borrowed.iter().copied());
                }
            }
            graph
        })
    }

    /// Opaques that may retain or reach a C# callback or trait (either because a
    /// method on that opaque takes `impl Fn`/`impl Trait`, or because a method
    /// taking a callback/trait or already-tainted opaque returns it). Built once
    /// per run to a fixed point so borrowed managed arrays cannot alias Rust
    /// slices across a re-entrant C# callback or trait invocation.
    fn callback_tainted_opaques(&self) -> &BTreeSet<hir::OpaqueId> {
        self.callback_tainted_opaques.get_or_init(|| {
            let methods: Vec<&Method> = self
                .tcx
                .all_types()
                .filter(|(_, ty)| !ty.attrs().disable)
                .flat_map(|(_, ty)| ty.methods())
                .chain(self.tcx.all_free_functions().map(|(_, f)| f))
                .filter(|m| !m.attrs.disable)
                .collect();

            let store_graph = self.store_graph();
            let mut tainted = BTreeSet::new();
            let mut changed = true;
            while changed {
                changed = false;
                for method in &methods {
                    let has_cb_or_trait = method
                        .params
                        .iter()
                        .any(|p| matches!(p.ty, hir::Type::Callback(_) | hir::Type::ImplTrait(_)));
                    let self_opaque = match method.param_self.as_ref().map(|s| &s.ty) {
                        Some(hir::SelfType::Opaque(path)) => Some(path.tcx_id),
                        _ => None,
                    };
                    let self_is_mut = matches!(
                        method.param_self.as_ref().map(|s| &s.ty),
                        Some(hir::SelfType::Opaque(path))
                            if path.owner.mutability == hir::Mutability::Mutable
                    );
                    let has_tainted_input = self_opaque.is_some_and(|id| tainted.contains(&id))
                        || method.params.iter().any(|p| {
                            matches!(&p.ty, hir::Type::Opaque(path) if tainted.contains(&path.tcx_id))
                        });

                    if has_cb_or_trait {
                        if let Some(id) = self_opaque {
                            changed |= tainted.insert(id);
                        }
                        for p in &method.params {
                            if let hir::Type::Opaque(path) = &p.ty {
                                if path.owner.mutability == hir::Mutability::Mutable {
                                    changed |= tainted.insert(path.tcx_id);
                                }
                            }
                        }
                    }

                    if has_tainted_input {
                        if self_is_mut {
                            if let Some(id) = self_opaque {
                                changed |= tainted.insert(id);
                            }
                        }
                        for p in &method.params {
                            if let hir::Type::Opaque(path) = &p.ty {
                                if path.owner.mutability == hir::Mutability::Mutable {
                                    changed |= tainted.insert(path.tcx_id);
                                }
                            }
                        }
                    }

                    if has_cb_or_trait || has_tainted_input {
                        let (success, error) = match &method.output {
                            hir::ReturnType::Infallible(s) | hir::ReturnType::Nullable(s) => {
                                (s, None)
                            }
                            hir::ReturnType::Fallible(s, e) => (s, e.as_ref()),
                        };
                        if let hir::SuccessType::OutType(hir::Type::Opaque(path)) = success {
                            changed |= tainted.insert(path.tcx_id);
                        }
                        if let Some(hir::Type::Opaque(path)) = error {
                            changed |= tainted.insert(path.tcx_id);
                        }
                    }
                }
                for (holder, sources) in store_graph {
                    if sources.iter().any(|s| tainted.contains(s)) {
                        changed |= tainted.insert(*holder);
                    }
                }
            }
            tainted
        })
    }

    fn callback_aliasing_reason(&self, method: &Method) -> Option<String> {
        for param in &method.params {
            match &param.ty {
                hir::Type::ImplTrait(_) => {
                    return Some(format!("trait parameter `{}`", param.name));
                }
                hir::Type::Callback(_) => {
                    return Some(format!("callback parameter `{}`", param.name));
                }
                _ => {}
            }
        }
        let tainted = self.callback_tainted_opaques();
        if let Some(hir::SelfType::Opaque(path)) = method.param_self.as_ref().map(|s| &s.ty) {
            if tainted.contains(&path.tcx_id) {
                return Some(format!(
                    "receiver `{}` which may hold a C# callback or trait",
                    self.opaque_name_borrowed(path)
                ));
            }
        }
        for param in &method.params {
            if let hir::Type::Opaque(path) = &param.ty {
                if tainted.contains(&path.tcx_id) {
                    return Some(format!(
                        "parameter `{}` of type `{}` which may hold a C# callback or trait",
                        param.name,
                        self.opaque_name_borrowed(path)
                    ));
                }
            }
        }
        None
    }

    fn stored_borrows(
        &self,
        method: &'tcx Method,
        inputs: &[StoredBorrowInput],
    ) -> Option<Vec<StoredBorrow>> {
        if let Some(input) = inputs
            .iter()
            .find(|input| input.opaque.as_ref().is_some_and(|o| o.static_reference))
        {
            self.errors.push_error(format!(
                "[.NET backend] `{}` is borrowed for `'static`, so Rust may keep it anywhere; a \
                 garbage-collected value can't promise to live that long",
                input.name
            ));
            return None;
        }

        let mut stored = Vec::new();
        for (h, s) in stored_pairs(method, inputs) {
            let (holder, source) = (&inputs[h], &inputs[s]);
            let Some(holder_opaque) = &holder.opaque else {
                continue;
            };
            let Some(source_opaque) = &source.opaque else {
                self.errors.push_error(format!(
                    "[.NET backend] `{}` may be stored inside `{}` (it shares a lifetime with \
                     `{}`'s type), but only opaque arguments can be kept alive that way; \
                     slices, strings and structs live only for the call",
                    source.name, holder.name, holder_opaque.type_name
                ));
                return None;
            };
            if source_opaque.manually_disposable {
                self.errors.push_error(format!(
                    "[.NET backend] `{source}` of type `{ty}` may be stored inside \
                     `{holder}`, but `{ty}` is manually disposable and disposing it would \
                     free memory `{holder}` still points to; remove `manually_disposable` \
                     from `{ty}` or don't store it",
                    source = source.name,
                    ty = source_opaque.type_name,
                    holder = holder.name,
                ));
                return None;
            }
            if reaches(self.store_graph(), source_opaque.id, holder_opaque.id) {
                self.errors.push_error(format!(
                    "[.NET backend] `{source}` may be stored inside `{holder}`, but a \
                     `{source_ty}` can already point back at a `{holder_ty}`, directly or \
                     through other values, so storing it could make a reference cycle",
                    source = source.name,
                    holder = holder.name,
                    source_ty = source_opaque.type_name,
                    holder_ty = holder_opaque.type_name,
                ));
                return None;
            }
            if source_opaque.exclusive {
                let reference_stored = source_opaque
                    .reference_lifetime
                    .is_some_and(|lt| storable(method, holder_opaque).contains(&lt));
                if !reference_stored {
                    self.errors.push_error(format!(
                        "[.NET backend] data borrowed through mutably borrowed `{source}` may be \
                         stored inside `{holder}`; that isn't supported, because ending the \
                         mutable borrow would invalidate `{holder}`",
                        source = source.name,
                        holder = holder.name,
                    ));
                    return None;
                }
                if !holder_opaque.manually_disposable {
                    self.errors.push_error(format!(
                        "[.NET backend] `{source}` is borrowed mutably and may be stored inside \
                         `{holder}`, which keeps it locked until `{holder}` is released; mark \
                         `{ty}` `#[diplomat::attr(dotnet, manually_disposable)]` so the caller \
                         can end the borrow with `Dispose()`",
                        source = source.name,
                        holder = holder.name,
                        ty = holder_opaque.type_name,
                    ));
                    return None;
                }
            }
            stored.push(StoredBorrow {
                holder: holder.name.clone(),
                source: source.name.clone(),
                exclusive: source_opaque.exclusive,
            });
        }

        Some(stored)
    }

    fn stored_borrow_statements(
        &self,
        inputs: &mut DotnetInputs,
        stored: &[StoredBorrow],
        ok_dependencies: &[String],
        err_dependencies: &[String],
    ) -> Option<Vec<String>> {
        let lease_of = |source: &str| {
            inputs
                .borrow_leases
                .iter()
                .find(|lease| lease.source == source)
                .map(|lease| lease.lease_expr.clone())
        };

        let mut checks = Vec::new();
        let mut after_call = Vec::new();
        for borrow in stored {
            let (Some(holder), Some(source)) = (lease_of(&borrow.holder), lease_of(&borrow.source))
            else {
                self.errors.push_error(format!(
                    "[.NET backend] no borrow lease was generated for `{}` stored inside `{}`",
                    borrow.source, borrow.holder
                ));
                return None;
            };
            let kept_elsewhere = stored
                .iter()
                .filter(|other| other.source == borrow.source)
                .count()
                > 1
                || ok_dependencies.contains(&borrow.source)
                || err_dependencies.contains(&borrow.source);
            if borrow.exclusive && kept_elsewhere {
                self.errors.push_error(format!(
                    "[.NET backend] mutably borrowed `{}` may be kept by more than one value; an \
                     exclusive borrow can have only one holder",
                    borrow.source
                ));
                return None;
            }
            let check = format!("LifetimeEdge.CheckHolder({holder});");
            if !checks.contains(&check) {
                checks.push(check);
            }
            after_call.push((
                borrow,
                format!("LifetimeEdge.Retain({holder}, ref {source});"),
            ));
        }

        // Retaining an exclusive source moves its lease away, so everything that source holds
        // must be retained first or it would find no lease and keep nothing.
        let mut ordered = Vec::with_capacity(after_call.len());
        while !after_call.is_empty() {
            let next = after_call
                .iter()
                .position(|(borrow, _)| {
                    !borrow.exclusive
                        || !after_call
                            .iter()
                            .any(|(other, _)| other.holder == borrow.source)
                })
                .expect("store_graph rejects cycles, so some retain is always ready");
            ordered.push(after_call.remove(next).1);
        }

        inputs.borrow_statements.extend(checks);
        Some(ordered)
    }

    fn manually_disposable_borrow_sources(
        &self,
        method: &'tcx Method,
        param_borrows: &[(ParamNames, ParamBorrowInfo<'tcx>)],
    ) -> BTreeMap<String, String> {
        let mut sources = BTreeMap::new();

        if let Some(param_self) = method.param_self.as_ref() {
            if let hir::SelfType::Opaque(path) = &param_self.ty {
                if path.resolve(self.tcx).attrs.manually_disposable {
                    sources.insert("this".to_string(), self.opaque_name_borrowed(path));
                }
            }
        }

        for (param, (names, _)) in method.params.iter().zip(param_borrows) {
            if let hir::Type::Opaque(path) = &param.ty {
                if path.resolve(self.tcx).attrs.manually_disposable {
                    sources.insert(names.local.clone(), self.opaque_name_borrowed(path));
                }
            }
        }

        sources
    }

    /// The receiver and opaque parameters this method borrows exclusively (`&mut`),
    /// keyed by the local name the generated body uses, valued by the C# type name.
    fn exclusive_borrow_sources(
        &self,
        method: &'tcx Method,
        param_borrows: &[(ParamNames, ParamBorrowInfo<'tcx>)],
    ) -> BTreeMap<String, String> {
        let mut sources = BTreeMap::new();

        if let Some(param_self) = method.param_self.as_ref() {
            if let hir::SelfType::Opaque(path) = &param_self.ty {
                if matches!(param_self.get_mutability(), hir::Mutability::Mutable) {
                    sources.insert("this".to_string(), self.opaque_name_borrowed(path));
                }
            }
        }

        for (param, (names, _)) in method.params.iter().zip(param_borrows) {
            if let hir::Type::Opaque(path) = &param.ty {
                if matches!(path.owner.mutability, hir::Mutability::Mutable) {
                    sources.insert(names.local.clone(), self.opaque_name_borrowed(path));
                }
            }
        }

        sources
    }

    /// A value born from an exclusive borrow is its source's only writer, so it keeps
    /// that borrow until it is released. Without `Dispose()` the only release is
    /// finalization, which would leave the source locked for an unbounded time.
    fn reject_undisposable_exclusive_borrows(
        &self,
        method_name: &str,
        output: &hir::ReturnType,
        ownership: Ownership,
        exclusive_sources: &BTreeMap<String, String>,
        ok_dependencies: &[String],
        err_dependencies: &[String],
    ) -> bool {
        let (ok_ty, err_ty) = match output {
            hir::ReturnType::Infallible(s) | hir::ReturnType::Nullable(s) => (s.as_type(), None),
            hir::ReturnType::Fallible(s, e) => (s.as_type(), e.as_ref()),
        };

        let mut rejected = false;
        // A shared view lets go of its borrow at construction, whatever it came from.
        if !matches!(ownership, Ownership::Borrowed(hir::Mutability::Immutable)) {
            rejected |= self.reject_undisposable_exclusive_arm(
                method_name,
                "return value",
                ok_ty,
                exclusive_sources,
                ok_dependencies,
            );
        }
        rejected |= self.reject_undisposable_exclusive_arm(
            method_name,
            "error value",
            err_ty,
            exclusive_sources,
            err_dependencies,
        );
        rejected
    }

    fn reject_undisposable_exclusive_arm(
        &self,
        method_name: &str,
        what: &str,
        ty: Option<&hir::OutType>,
        exclusive_sources: &BTreeMap<String, String>,
        dependencies: &[String],
    ) -> bool {
        let Some(hir::Type::Opaque(path)) = ty else {
            return false;
        };
        let held: Vec<String> = dependencies
            .iter()
            .filter_map(|source| {
                exclusive_sources
                    .get(source)
                    .map(|source_type| format!("`{source}` of type `{source_type}`"))
            })
            .collect();
        if held.is_empty() || path.resolve(self.tcx).attrs.manually_disposable {
            return false;
        }

        let returned = self.opaque_name(path);
        self.errors.push_error(format!(
            "[.NET backend] {what} of method `{method_name}` is `{returned}`, which keeps an \
             exclusive borrow of {} until it is released; mark `{returned}` \
             `#[diplomat::attr(dotnet, manually_disposable)]` so the caller can end the borrow \
             with `Dispose()`, or return a value that does not borrow",
            held.join(", ")
        ));
        true
    }

    fn reject_manually_disposable_borrows(
        &self,
        method_name: &str,
        source_types: &BTreeMap<String, String>,
        ok_dependencies: &[String],
        err_dependencies: &[String],
    ) -> bool {
        let retained_sources: BTreeSet<String> = ok_dependencies
            .iter()
            .chain(err_dependencies)
            .cloned()
            .collect();
        let mut rejected = false;

        for source in retained_sources {
            if let Some(source_type) = source_types.get(&source) {
                self.errors.push_error(format!(
                    "[.NET backend] method `{method_name}` returns a value that retains a borrow \
                     from manually disposable source `{source}` of type `{source_type}`; return \
                     an independent value or remove `manually_disposable` from `{source_type}`"
                ));
                rejected = true;
            }
        }

        rejected
    }

    /// Sometimes a method hands back a value that's really just pointing into
    /// another object instead of owning its own. If the garbage collector frees
    /// that other object too early, the returned value is left pointing at freed
    /// memory. So this figures out which objects we need to keep alive: `"this"`
    /// if it borrows from the receiver, or the parameter's name if it borrows
    /// from a parameter.
    ///
    /// An `OpaqueParam` edge is a managed source-handle dependency (see
    /// `dependencies_array_expr`). Retained edges from manually disposable
    /// sources are rejected before templates render. A
    /// `&[u8]`/`&[u32]` param the success value borrows contributes its own
    /// pin holder instead — an unrelated, this-wrapper-only concern (see
    /// `edges_array_expr`), never shared with another wrapper. For borrows we
    /// can't safely handle yet — strings (pinned only while the call runs),
    /// struct lifetimes, or anything the error arm borrows from a slice — it
    /// gives up and returns `None` with an error, instead of generating code
    /// that could crash.
    ///
    /// Returns the success return wrapper's two keep-alive groups, and the
    /// thrown exception's dependency list (pins are structurally impossible
    /// on the error arm — `OutputArm::pin_for` always returns `None` there).
    fn borrowed_output_keep_alive_edges(
        &self,
        method: &'tcx Method,
        inputs: &DotnetInputs,
        borrow_map: &BTreeMap<hir::Lifetime, BorrowedLifetimeInfo<'tcx>>,
        ownership: Ownership,
    ) -> Option<KeepAliveResult> {
        // The Ok value's keep-alive edges ride on the returned wrapper, the Err
        // value's on the thrown exception — so compute each from where that
        // output type borrows, rather than pre-splitting the method's lifetimes.
        let (ok_ty, err_ty) = match &method.output {
            hir::ReturnType::Infallible(s) | hir::ReturnType::Nullable(s) => (s.as_type(), None),
            hir::ReturnType::Fallible(s, e) => (s.as_type(), e.as_ref()),
        };

        // A borrowed return's Dispose never runs Rust's destructor, so
        // unpinning there would free the buffer while Rust still holds it.
        let ok_pins: &[SlicePin] = if ownership.is_owned() {
            &inputs.borrowed_slice_pins
        } else {
            &[]
        };
        let (ok_dependencies, ok_pins) = match ok_ty {
            Some(ty) => self.output_keep_alive_edges(ty, borrow_map, OutputArm::Ok(ok_pins))?,
            None => (Vec::new(), Vec::new()),
        };
        let err_dependencies = match err_ty {
            Some(ty) => {
                let (err_dependencies, err_pins) =
                    self.output_keep_alive_edges(ty, borrow_map, OutputArm::Err)?;
                debug_assert!(
                    err_pins.is_empty(),
                    "the error arm can never pin a slice param — OutputArm::pin_for(Err) is \
                     always None"
                );
                err_dependencies
            }
            None => Vec::new(),
        };

        Some(KeepAliveResult {
            ok_dependencies,
            ok_pins,
            err_dependencies,
        })
    }

    fn borrow_dependencies(
        &self,
        inputs: &DotnetInputs,
        sources: Vec<String>,
    ) -> Option<Vec<String>> {
        sources
            .into_iter()
            .map(|source| {
                inputs
                    .borrow_leases
                    .iter()
                    .find(|lease| lease.source == source)
                    .map(|lease| format!("LifetimeEdge.Move(ref {})", lease.lease_expr))
                    .or_else(|| {
                        self.errors.push_error(format!(
                            "[.NET backend] no borrow lease was generated for opaque source `{source}`"
                        ));
                        None
                    })
            })
            .collect()
    }

    /// Keep-alive edges contributed by one output type: the receiver / opaque
    /// parameters its non-static lifetimes borrow from, looked up in the
    /// method's borrow map. This mirrors how the other backends derive lifetime
    /// edges while handling an output type (e.g. Kotlin's return conversions),
    /// instead of threading a separate per-arm lifetime set. `arm` names the
    /// arm for diagnostics and says whether pins may be rooted; returns `None`
    /// (diagnostic pushed) for borrow kinds the backend can't keep alive yet.
    ///
    /// Returns `(dependencies, pins)`: `OpaqueParam` edges (real cross-wrapper
    /// source-handle edges) are kept separate
    /// from `SliceParam` pin holders (this wrapper's own pinned buffer,
    /// unrelated to any other wrapper) because the two have entirely
    /// different release paths on the C# side. Each dependency is the bare
    /// call-site expression naming the source (`"this"` or a parameter's
    /// local name) — no separate id lookup is needed since role
    /// classification no longer exists.
    fn output_keep_alive_edges(
        &self,
        out_ty: &hir::OutType,
        borrow_map: &BTreeMap<hir::Lifetime, BorrowedLifetimeInfo<'tcx>>,
        arm: OutputArm<'_>,
    ) -> Option<OutputKeepAliveEdges> {
        let what = arm.what();
        let lifetimes: BTreeSet<hir::Lifetime> = out_ty
            .lifetimes()
            .filter_map(|lt| match lt {
                hir::MaybeStatic::NonStatic(lt) => Some(lt),
                hir::MaybeStatic::Static => None,
            })
            .collect();

        let mut dependencies: Vec<String> = Vec::new();
        let mut pins: Vec<String> = Vec::new();
        for (lt, borrow_info) in borrow_map {
            if !lifetimes.contains(lt) {
                continue;
            }
            for edge in &borrow_info.incoming_edges {
                match &edge.kind {
                    LifetimeEdgeKind::OpaqueParam => {
                        if !dependencies.contains(&edge.param_name) {
                            dependencies.push(edge.param_name.clone());
                        }
                    }
                    // A pinned param roots its holder; any other slice/string
                    // param is call-scoped, so a borrowing return would dangle.
                    // BorrowedSpan is intentionally not a pin owner: it would
                    // keep the input pinned until nondeterministic finalization.
                    LifetimeEdgeKind::SliceParam => match arm.pin_for(&edge.param_name) {
                        Some(pin) => {
                            if !pins.contains(&pin.pin_local) {
                                pins.push(pin.pin_local.clone());
                            }
                        }
                        None => {
                            self.errors.push_error(format!(
                                "[.NET backend] {what} borrows from slice/string parameter \
                                     `{}`; only owned opaque success returns borrowing from \
                                     `&[u8]`/`&[u32]`/`&DiplomatStr`/`&DiplomatStr16` parameters \
                                     are supported — a borrowed span (`&str`/`&[T]`) would defer \
                                     unpinning until finalization, and other positions still pin \
                                     only for the duration of the call",
                                edge.param_name
                            ));
                            return None;
                        }
                    },
                    // No struct edge-plumbing yet.
                    LifetimeEdgeKind::StructLifetime(..) => {
                        self.errors.push_error(format!(
                            "[.NET backend] {what} borrows through a struct lifetime; keep-alive \
                             edges for struct-borrowed returns are not yet supported"
                        ));
                        return None;
                    }
                    other => {
                        self.errors.push_error(format!(
                            "[.NET backend] {what} borrow kind not yet supported: {other:?}"
                        ));
                        return None;
                    }
                }
            }
        }
        Some((dependencies, pins))
    }

    /// The accessor role of a method, if HIR gave it one: which half of which
    /// property it is, and what that half puts on the wire.
    ///
    /// Only *instance* accessors reach here — `static_accessors` is off, so HIR
    /// never marks a static method as one.
    fn accessor_info(
        &self,
        method: &'tcx Method,
        return_type: &DotnetReturnType,
        nullable: bool,
        inputs: &DotnetInputs,
    ) -> Option<AccessorInfo> {
        let param_self = method.param_self.as_ref()?;

        let (kind, name) = match &method.attrs.special_method {
            Some(SpecialMethod::Getter(name)) => (AccessorKind::Getter, name),
            Some(SpecialMethod::Setter(name)) => (AccessorKind::Setter, name),
            _ => return None,
        };
        // A `&mut self` getter is free to change the value it reports, and a C#
        // property gets read more than once — by a debugger watch, a serializer,
        // or just twice in a row. A one-shot `self.x.take()` behind a property
        // drains to null on the second read, so refuse it. Setters keep
        // `&mut self`; assigning is the whole point.
        if kind == AccessorKind::Getter {
            if let hir::SelfType::Opaque(p) = &param_self.ty {
                if matches!(p.owner.mutability, hir::Mutability::Mutable) {
                    self.errors.push_error(format!(
                        "[.NET backend] getter `{}` takes `&mut self`, so reading the property \
                         could change the value — a C# property has to look idempotent. Drop the \
                         `getter` attribute, or take `&self`.",
                        method.name.as_str()
                    ));
                    return None;
                }
            }
        }
        let value = match kind {
            AccessorKind::Getter => {
                AccessorValue::nullable_if(nullable, self.return_marshal(return_type)?)
            }
            // HIR guarantees a setter takes exactly one parameter, so the first
            // one is the value being assigned.
            //
            // A callback is the only parameter shape with no property type.
            AccessorKind::Setter => inputs.setter_value.clone().or_else(|| {
                self.errors.push_error(
                    "[.NET backend] this setter's parameter cannot be a property type (a \
                     callback can't be assigned through one); drop the `setter` attribute or \
                     disable the method for .NET."
                        .to_string(),
                );
                None
            })?,
        };
        Some(AccessorInfo {
            name: self.formatter.fmt_accessor_name(name.as_deref(), method),
            kind,
            rust_name: method.name.as_str().to_string(),
            value,
        })
    }

    /// How a getter's return value presents as a property.
    fn return_marshal(&self, return_type: &DotnetReturnType) -> Option<AccessorMarshal> {
        Some(match return_type {
            DotnetReturnType::Primitive(p) => AccessorMarshal::Primitive(*p),
            DotnetReturnType::Opaque(name) => AccessorMarshal::Opaque(name.clone()),
            DotnetReturnType::Struct(name) => AccessorMarshal::Struct(name.clone()),
            DotnetReturnType::Enum(name) => AccessorMarshal::Enum(name.clone()),
            DotnetReturnType::BorrowedSpan(elem) => AccessorMarshal::BorrowedSpanReturn(*elem),
            // A `DiplomatWrite` getter is `void` on the wire but `string` to the
            // caller — and `void` is not a legal property type anyway.
            DotnetReturnType::Write => AccessorMarshal::WrittenUtf8,
            DotnetReturnType::OwnedByteSlice => AccessorMarshal::OwnedBytesReturn,
            DotnetReturnType::Unit => {
                self.errors.push_error(
                    "[.NET backend] a getter has to return something, and this one returns \
                     `()`. Drop the `getter` attribute, or return a value."
                        .to_string(),
                );
                return None;
            }
        })
    }

    /// Lower a method's [`hir::ReturnType`] to a [`ReturnLowering`].
    ///
    /// Three sequential bindings, top to bottom — read the whole story without
    /// jumping. No nested cartesian-product matching between Fallible /
    /// Infallible / Nullable and the success type; each HIR variant appears
    /// in exactly one arm.
    pub(super) fn lower_return(&self, output: &hir::ReturnType) -> Option<ReturnLowering> {
        // 1. Decompose the HIR shape into the three orthogonal axes:
        //    success type, optional error, optional "wrap in Option".
        //
        //    Note: Option<Box<T>> hits the Infallible arm too — HIR encodes
        //    nullability on the opaque path itself via `is_optional()`,
        //    not in the ReturnType variant, because the pointer carries
        //    null natively (no wrapper struct needed on the wire).
        // `failed` is `Some(Some(ty))` when the error is a concrete type,
        // `Some(None)` for the unit error `()`, and `None` for infallible.
        // The double-Option distinguishes "no failure path" from "failure
        // path with no payload" — the latter is the `Result<T, ()>` shape.
        let (success, failed, is_nullable_path) = match output {
            hir::ReturnType::Infallible(s) => (s, None, false),
            hir::ReturnType::Fallible(s, Some(err)) => (s, Some(Some(err)), false),
            hir::ReturnType::Fallible(s, None) => (s, Some(None), false),
            // `Option<()>` would lower into a `DiplomatOptionvoid` helper
            // struct with a `void` field and an idiomatic signature of
            // `void?` — both invalid C#. Reject up-front rather than
            // emitting broken code. Same treatment if it ever shows up as
            // a `DiplomatWrite` nullable (`Option<&mut DiplomatWrite>`).
            hir::ReturnType::Nullable(hir::SuccessType::Unit) => {
                self.errors.push_error(
                    "[.NET backend] `Option<()>` return is not supported — \
                     a nullable unit has no representation in C#. Return \
                     `bool` instead, or use `Result<(), E>` if you need a \
                     failure-arm with no payload."
                        .to_string(),
                );
                return None;
            }
            hir::ReturnType::Nullable(hir::SuccessType::Write(..)) => {
                self.errors.push_error(
                    "[.NET backend] `Option<&mut DiplomatWrite>` return is not supported."
                        .to_string(),
                );
                return None;
            }
            hir::ReturnType::Nullable(s) => (s, None, true),
        };

        // 2. Lower the success side. Detect "this opaque return was
        //    originally Option<Box<T>>" via the Optional marker on the
        //    opaque path — this is Path A (pointer-nullable) for Option.
        let mut pointer_nullable = false;
        let mut ownership = Ownership::Owned;
        let return_type = match success {
            hir::SuccessType::Unit => DotnetReturnType::Unit,
            hir::SuccessType::Write(..) => DotnetReturnType::Write,
            hir::SuccessType::OutType(hir::Type::Primitive(p)) => {
                DotnetReturnType::Primitive(self.lower_primitive(p)?)
            }
            hir::SuccessType::OutType(hir::Type::Opaque(p)) => {
                // Borrowed opaque returns use a non-owning handle — Dispose/finalizer
                // skip Destroy because Rust still owns the pointer.
                ownership = if p.is_owned() {
                    Ownership::Owned
                } else {
                    Ownership::Borrowed(p.owner.mutability())
                };
                if p.is_optional() {
                    pointer_nullable = true;
                }
                DotnetReturnType::Opaque(self.opaque_name(p))
            }
            hir::SuccessType::OutType(hir::Type::Struct(p)) => {
                DotnetReturnType::Struct(self.returnable_struct_name(p)?)
            }
            hir::SuccessType::OutType(hir::Type::Enum(p)) => {
                DotnetReturnType::Enum(self.enum_name(p))
            }
            hir::SuccessType::OutType(hir::Type::Slice(slice)) => match slice {
                hir::Slice::Str(Some(lifetime), encoding) => {
                    // `'static` string returns have no managed owner to root
                    // and no dispose path on DiplomatBorrowedSpan — reject
                    // until there's an explicit static-slice design.
                    if matches!(lifetime, hir::MaybeStatic::Static) {
                        self.errors.push_error(
                            "[.NET backend] `'static` string returns are not supported \
                             today — return via `DiplomatWrite`, borrow from an opaque \
                             owner, or disable this API for .NET."
                                .to_string(),
                        );
                        return None;
                    }
                    let elem = match encoding {
                        hir::StringEncoding::Utf8 | hir::StringEncoding::UnvalidatedUtf8 => {
                            BorrowedSpanElement::Byte
                        }
                        hir::StringEncoding::UnvalidatedUtf16 => BorrowedSpanElement::Char,
                        other => {
                            self.errors.push_error(format!(
                                "[.NET backend] borrowed string return encoding not yet \
                                 supported: {other:?}"
                            ));
                            return None;
                        }
                    };
                    // Span never owns the bytes — pin holders must not ride
                    // on it (no Dispose to unpin). Slice-param borrow edges
                    // are rejected later via ownership == Borrowed.
                    ownership = Ownership::Borrowed(hir::Mutability::Immutable);
                    DotnetReturnType::BorrowedSpan(elem)
                }
                // Owned string returns (`Box<str>`) need the separately-decided
                // owned-slice-return design (see DECISIONS.md) — not
                // implemented here, don't re-litigate it.
                hir::Slice::Str(None, _) => {
                    self.errors.push_error(
                        "[.NET backend] owned string return (`Box<str>`) is not yet \
                         supported."
                            .to_string(),
                    );
                    return None;
                }
                hir::Slice::Primitive(MaybeOwn::Borrow(reference), primitive_type) => {
                    if matches!(reference.lifetime, hir::MaybeStatic::Static) {
                        self.errors.push_error(
                            "[.NET backend] `'static` slice returns are not supported \
                             today — borrow from an opaque owner, or disable this API \
                             for .NET."
                                .to_string(),
                        );
                        return None;
                    }
                    let elem = match primitive_type {
                        hir::PrimitiveType::Byte | hir::PrimitiveType::Int(hir::IntType::U8) => {
                            BorrowedSpanElement::Byte
                        }
                        hir::PrimitiveType::Int(hir::IntType::U32) => BorrowedSpanElement::UInt32,
                        other => {
                            self.errors.push_error(format!(
                                "[.NET backend] borrowed slice return element type not yet \
                                 supported: {other:?}"
                            ));
                            return None;
                        }
                    };
                    ownership = Ownership::Borrowed(reference.mutability);
                    DotnetReturnType::BorrowedSpan(elem)
                }
                hir::Slice::Primitive(MaybeOwn::Own, primitive_type) => {
                    if !matches!(
                        primitive_type,
                        hir::PrimitiveType::Byte | hir::PrimitiveType::Int(hir::IntType::U8)
                    ) {
                        self.errors.push_error(format!(
                            "[.NET backend] owned slice return not yet supported for element \
                             type {primitive_type:?}; only owned `u8`/`DiplomatByte` slices \
                             (`Box<[u8]>`) are supported today"
                        ));
                        return None;
                    }
                    // `Option<Box<[u8]>>` is a tagged DiplomatOption on the wire and
                    // `RustVec?` idiomatically (None → null), same Path B as
                    // primitives/structs/enums.
                    DotnetReturnType::OwnedByteSlice
                }
                other => {
                    self.errors.push_error(format!(
                        "[.NET backend] slice return type not yet supported: {other:?}"
                    ));
                    return None;
                }
            },
            other => {
                self.errors.push_error(format!(
                    "[.NET backend] success return type not yet supported: {other:?}"
                ));
                return None;
            }
        };

        // 3. If there's an error: register the (Ok, Err) pair and build
        //    the ErrorInfo for the throw site. `Result<T, ()>` (unit err)
        //    takes the `Unit` variant — same wire shape (DiplomatResult
        //    struct with a tag byte) but no err payload field, and the
        //    failure arm throws a built-in `InvalidOperationException`
        //    without per-method exception class generation.
        let error_info = match failed {
            Some(err) => {
                let error_type = match err {
                    Some(ty) => DotnetErrorType::new(ty, self)?,
                    None => DotnetErrorType::Unit,
                };
                let exception_name = error_type.exception_name(self.exception_trim_suffix);
                let result = DotnetResult::new(
                    self.namespace.to_string(),
                    return_type.clone(),
                    error_type,
                    exception_name,
                );
                let info = result.error_info();
                self.result_struct_registry
                    .borrow_mut()
                    .insert(result.key(), result);
                Some(info)
            }
            None => None,
        };

        // 4. If the return is wrapped in Option: either Path A (pointer
        //    null carries the None) or Path B (DiplomatOption<T> tagged
        //    struct on the wire). Path B registers a runtime helper struct.
        let option_info = if pointer_nullable {
            Some(OptionInfo::nullable_pointer())
        } else if is_nullable_path {
            let option = DotnetOption::new(self.namespace.to_string(), return_type.clone());
            let info = option.option_info();
            self.option_struct_registry
                .borrow_mut()
                .insert(option.key(), option);
            Some(info)
        } else {
            None
        };

        Some(ReturnLowering {
            return_type,
            error_info,
            option_info,
            ownership,
        })
    }

    /// Lower `param_self` + user `params` into the joined-string surfaces
    /// templates consume. `param_borrows` pairs each param's names with its
    /// borrow classification, both from the caller's single visitor pass. `None`
    /// (with a recorded diagnostic) if any input uses an unsupported shape.
    pub(super) fn lower_inputs(
        &self,
        method_context: StructMethodContext<'tcx>,
        param_borrows: Vec<(ParamNames, ParamBorrowInfo<'tcx>)>,
    ) -> Option<DotnetInputs> {
        let method = method_context.method();
        let mut used_local_names = param_borrows
            .iter()
            .map(|(names, _)| names.local.clone())
            .collect();
        let self_lowering = match method.param_self.as_ref() {
            Some(s) => Some(self.lower_self(s, &mut used_local_names)?),
            None => None,
        };
        let mut param_lowerings: Vec<InputLowering> = Vec::with_capacity(method.params.len());
        for (p, (names, borrow_info)) in method.params.iter().zip(param_borrows) {
            param_lowerings.push(self.lower_input(
                MethodInputContext::new(method_context, p, names.raw, names.local),
                borrow_info,
                &mut used_local_names,
            )?);
        }

        let mut raw_params = Vec::new();
        let mut idiomatic_params = Vec::new();
        let mut call_args = Vec::new();
        let mut validation_statements = Vec::new();
        let mut borrow_declarations = Vec::new();
        let mut borrow_statements = Vec::new();
        let mut borrow_release_statements = Vec::new();
        let mut borrow_leases = Vec::new();
        let mut fix_statements = Vec::new();
        let mut to_bytes_statements = Vec::new();
        let mut callback_delegates = Vec::new();
        let mut setter_value = None;
        let mut keep_alive_targets = Vec::new();
        let mut borrowed_slice_pins = Vec::new();
        let mut callback_bindings = Vec::new();
        let mut trait_bindings = Vec::new();

        if let Some(s) = &self_lowering {
            raw_params.push(s.raw_param.as_str());
            call_args.push(s.raw_call_arg.clone());
            if let Some(target) = &s.keep_alive_target {
                keep_alive_targets.push(target.clone());
            }
            if let Some(statement) = &s.borrow_statement {
                borrow_statements.push(statement.clone());
            }
            if let Some(declaration) = &s.borrow_declaration {
                borrow_declarations.push(declaration.clone());
            }
            if let Some(lease) = &s.borrow_lease {
                borrow_leases.push(lease.clone());
                borrow_release_statements.push(format!("{}?.Release();", lease.lease_expr));
            }
            // self contributes nothing to the idiomatic decl — `this` is implicit.
        }

        for p in &param_lowerings {
            raw_params.push(p.raw_param.as_str());
            idiomatic_params.push(p.idiomatic_param.as_str());
            if let Some(binding) = &p.callback_binding {
                call_args.push(binding.local_name.clone());
                callback_bindings.push(binding.clone());
            } else if let Some(binding) = &p.trait_binding {
                call_args.push(binding.local_name.clone());
                trait_bindings.push(binding.clone());
            } else {
                call_args.push(p.raw_call_arg.clone());
            }
            // HIR guarantees a setter takes exactly one parameter, so the first
            // one is the value being assigned.
            if method_context.is_setter() && setter_value.is_none() {
                setter_value = p.accessor_value.clone();
            }
            if let Some(validation) = &p.validation_statement {
                // A single validation entry may encode multiple statements
                // separated by `\n` (e.g. a null check + a cached-AsFFI
                // declaration + a disposed check). Split them out so each
                // becomes its own template iteration, picking up the
                // surrounding indent uniformly.
                for line in validation.split('\n') {
                    let line = line.trim();
                    if !line.is_empty() {
                        validation_statements.push(line.to_string());
                    }
                }
            }
            if let Some(fix) = &p.fix_statement {
                fix_statements.push(fix.clone());
            }
            if let Some(to_bytes) = &p.to_bytes_statement {
                to_bytes_statements.push(to_bytes.clone());
            }
            if let Some(delegate) = &p.callback_delegate {
                callback_delegates.push(delegate.clone());
            }
            if let Some(target) = &p.keep_alive_target {
                keep_alive_targets.push(target.clone());
            }
            if let Some(statement) = &p.borrow_statement {
                borrow_statements.push(statement.clone());
            }
            if let Some(declaration) = &p.borrow_declaration {
                borrow_declarations.push(declaration.clone());
            }
            if let Some(lease) = &p.borrow_lease {
                borrow_leases.push(lease.clone());
                borrow_release_statements.push(format!("{}?.Release();", lease.lease_expr));
            }
            if let Some(pin) = &p.borrowed_slice_pin {
                borrowed_slice_pins.push(pin.clone());
            }
        }

        let result_local = Self::unique_local_name(&mut used_local_names, "result".to_string());

        Some(DotnetInputs {
            raw_params: raw_params.join(", "),
            idiomatic_params: idiomatic_params.join(", "),
            raw_call_args: call_args.join(", "),
            validation_statements,
            borrow_declarations,
            borrow_statements,
            borrow_release_statements,
            borrow_leases,
            fix_statements,
            to_bytes_statements,
            callback_delegates,
            setter_value,
            keep_alive_targets,
            borrowed_slice_pins,
            callback_bindings,
            trait_bindings,
            result_local,
        })
    }

    fn lower_self(
        &self,
        this: &hir::ParamSelf,
        used_local_names: &mut BTreeSet<String>,
    ) -> Option<InputLowering> {
        Some(match &this.ty {
            hir::SelfType::Opaque(p) => {
                let name = self.opaque_name_borrowed(p);
                let kind = match this.get_mutability() {
                    hir::Mutability::Immutable => "BorrowKind.Shared",
                    hir::Mutability::Mutable => "BorrowKind.Exclusive",
                };
                let lease_var = Self::unique_local_name(used_local_names, "selfLease".to_string());
                InputLowering {
                    raw_param: format!("{name}* handle"),
                    idiomatic_param: String::new(),
                    raw_call_arg: format!("{lease_var}!.Ptr"),
                    borrow_declaration: Some(format!(
                        "BorrowLease<Raw.{name}>? {lease_var} = null;"
                    )),
                    borrow_statement: Some(format!("{lease_var} = _diplomatHandle.Lease({kind});")),
                    borrow_lease: Some(OpaqueBorrowLease {
                        source: "this".into(),
                        lease_expr: lease_var,
                    }),
                    ..Default::default()
                }
            }
            hir::SelfType::Struct(p) => {
                let name = self.struct_name(p);
                InputLowering {
                    raw_param: format!("{name} self"),
                    idiomatic_param: String::new(),
                    raw_call_arg: "this.AsFFI()".into(),
                    ..Default::default()
                }
            }
            hir::SelfType::Enum(_) => {
                self.errors.push_error(
                    "[.NET backend] enum receiver (`&self` / `&mut self` on an enum) \
                     is not yet supported"
                        .to_string(),
                );
                return None;
            }
            other => {
                self.errors.push_error(format!(
                    "[.NET backend] self type not yet supported: {other:?}"
                ));
                return None;
            }
        })
    }

    /// Derive a C# local-variable name for a slice parameter's pointer / byte
    /// buffer. Built from the *un-escaped* base identifier and then escaped
    /// once, so a keyword param such as `class` yields a valid `classPtr`
    /// rather than `@classPtr` — where the `@` would only have escaped the
    /// original token, leaving the suffixed name parsed as `classPtr` anyway.
    fn slice_local_name(&self, base: &str, suffix: &str) -> String {
        self.formatter
            .fmt_param_name(&format!("{base}{suffix}"))
            .into_owned()
    }

    fn unique_local_name(used: &mut BTreeSet<String>, preferred: String) -> String {
        if used.insert(preferred.clone()) {
            return preferred;
        }

        for suffix in 2.. {
            let candidate = format!("{preferred}{suffix}");
            if used.insert(candidate.clone()) {
                return candidate;
            }
        }

        unreachable!()
    }

    /// Lowers a parameter that's always immutable and always borrowed, and
    /// whose C# idiomatic surface is an array/`ReadOnlyMemory` of some
    /// blittable element type pinned directly onto the wire struct — shared
    /// by `&[u8]`/`&[u32]` primitive slices and by `&DiplomatStr`
    /// (`StringEncoding::UnvalidatedUtf8`), which carries no caller-side
    /// validity contract and so is really just `&[u8]` tagged as
    /// string-like.
    fn lower_immutable_element_slice(
        &self,
        input_context: &MethodInputContext<'tcx>,
        borrow_info: ParamBorrowInfo<'tcx>,
        shape: ImmutableElementShape<'_>,
        mutability: hir::Mutability,
    ) -> Option<InputLowering> {
        let ImmutableElementShape {
            element,
            ptr_type,
            immutable_class,
            mutable_class,
        } = shape;
        let element_type = element.element_type();
        let arg_name = input_context.local_name();
        let raw_name = input_context.raw_name();
        if let Some(reason) = self.callback_aliasing_reason(input_context.method().method()) {
            self.errors.push_error(format!(
                "[.NET backend] parameter `{arg_name}` borrows a mutable managed slice in a \
                 method that may invoke a C# callback or trait (via {reason}); mutating that \
                 array (or reading it during `&mut`) from inside the callback causes Rust \
                 aliasing UB. Pass an opaque buffer (guarded by RustHandle borrow leases) \
                 instead, or disable this method for .NET."
            ));
            return None;
        }
        let ptr = self.slice_local_name(input_context.local_base(), "Ptr");

        Some(if matches!(borrow_info, ParamBorrowInfo::BorrowedSlice) {
            if matches!(mutability, hir::Mutability::Mutable) {
                self.errors.push_error(format!(
                    "[.NET backend] mutable slice parameter `{arg_name}` borrowed \
                     by the output is not yet supported; ReadOnlyMemory cannot hand \
                     Rust a mutable view"
                ));
                return None;
            }
            let pin = self.slice_local_name(input_context.local_base(), "Pin");
            InputLowering {
                raw_param: format!("{immutable_class} {raw_name}"),
                idiomatic_param: format!("ReadOnlyMemory<{element_type}> {arg_name}"),
                raw_call_arg: format!(
                    "new {immutable_class} {{ Ptr = ({ptr_type}*){pin}.Pointer, Len = (nuint){arg_name}.Length }}"
                ),
                borrowed_slice_pin: Some(SlicePin {
                    arg_name: arg_name.to_string(),
                    pin_local: pin,
                }),
                accessor_value: Some(AccessorValue::plain(AccessorMarshal::PinnedMemoryParam(
                    element,
                ))),
                ..Default::default()
            }
        } else {
            let slice_class = match mutability {
                hir::Mutability::Mutable => mutable_class,
                hir::Mutability::Immutable => immutable_class,
            };

            InputLowering {
                raw_param: format!("{slice_class} {raw_name}"),
                idiomatic_param: format!("{element_type}[] {arg_name}"),
                raw_call_arg: format!(
                    "new {slice_class} {{ Ptr = {ptr}, Len = (nuint){arg_name}.Length }}"
                ),
                // Non-optional slice param — null array is a contract
                // violation. Without this check the `{arg_name}.Length` in
                // the call arg throws a bare `NullReferenceException` with
                // no parameter name.
                validation_statement: Some(format!(
                    "if ({arg_name} == null) throw new ArgumentNullException(nameof({arg_name}));"
                )),
                fix_statement: Some(format!("fixed ({ptr_type}* {ptr} = {arg_name})")),
                accessor_value: Some(AccessorValue::plain(AccessorMarshal::ManagedArrayParam(
                    element,
                ))),
                ..Default::default()
            }
        })
    }

    fn lower_input(
        &self,
        input_context: MethodInputContext<'tcx>,
        borrow_info: ParamBorrowInfo<'tcx>,
        used_local_names: &mut BTreeSet<String>,
    ) -> Option<InputLowering> {
        let arg_name = input_context.local_name();
        let raw_name = input_context.raw_name();
        // Every text marshal presents as `PropertyType::Text` — `string` — so a
        // `&DiplomatStr` parameter inside a property marshals like `&str` instead
        // of taking its zero-copy `byte[]` shape. See `gen::accessor`.
        let in_accessor = input_context.method().is_setter();
        Some(match &input_context.param().ty {
            hir::Type::Primitive(p) => {
                let primitive = self.lower_primitive(p)?;
                let ty = primitive.to_string();
                let raw_ty = if matches!(primitive, DotnetPrimitives::Bool) {
                    "[MarshalAs(UnmanagedType.U1)] bool".to_string()
                } else {
                    ty.clone()
                };
                InputLowering {
                    raw_param: format!("{raw_ty} {raw_name}"),
                    idiomatic_param: format!("{ty} {arg_name}"),
                    raw_call_arg: arg_name.to_string(),
                    accessor_value: Some(AccessorValue::plain(AccessorMarshal::Primitive(
                        primitive,
                    ))),
                    ..Default::default()
                }
            }
            hir::Type::Opaque(p) => {
                let ty = self.opaque_name_borrowed(p);
                let optional = p.is_optional();
                let kind = match p.owner.mutability {
                    hir::Mutability::Immutable => "BorrowKind.Shared",
                    hir::Mutability::Mutable => "BorrowKind.Exclusive",
                };
                let idiomatic_ty = if optional {
                    format!("{ty}?")
                } else {
                    ty.clone()
                };
                let lease_var = Self::unique_local_name(
                    used_local_names,
                    self.slice_local_name(input_context.local_base(), "Lease"),
                );
                let validation_statement = if optional {
                    None
                } else {
                    Some(format!(
                        "if ({arg_name} == null) throw new ArgumentNullException(nameof({arg_name}));"
                    ))
                };
                let borrow_statement = if optional {
                    format!(
                        "{lease_var} = {arg_name} == null ? null : {arg_name}._diplomatHandle.Lease({kind});"
                    )
                } else {
                    format!("{lease_var} = {arg_name}._diplomatHandle.Lease({kind});")
                };
                InputLowering {
                    raw_param: format!("{ty}* {raw_name}"),
                    idiomatic_param: format!("{idiomatic_ty} {arg_name}"),
                    raw_call_arg: if optional {
                        format!("{lease_var} == null ? null : {lease_var}.Ptr")
                    } else {
                        format!("{lease_var}!.Ptr")
                    },
                    validation_statement,
                    borrow_declaration: Some(format!("BorrowLease<Raw.{ty}>? {lease_var} = null;")),
                    borrow_statement: Some(borrow_statement),
                    borrow_lease: Some(OpaqueBorrowLease {
                        source: arg_name.to_string(),
                        lease_expr: lease_var,
                    }),
                    accessor_value: Some(AccessorValue::nullable_if(
                        optional,
                        AccessorMarshal::Opaque(ty),
                    )),
                    ..Default::default()
                }
            }
            hir::Type::Slice(slice) => {
                self.lower_slice_input(input_context, slice, borrow_info, in_accessor, false)?
            }
            hir::Type::DiplomatOption(inner) => match &**inner {
                hir::Type::Slice(slice) if !in_accessor => {
                    self.lower_slice_input(input_context, slice, borrow_info, in_accessor, true)?
                }
                other => {
                    self.errors.push_error(format!(
                        "[.NET backend] optional input not yet supported: {other:?}"
                    ));
                    return None;
                }
            },
            hir::Type::Callback(callback) => {
                self.lower_callback_input(input_context, callback, used_local_names)?
            }
            hir::Type::ImplTrait(trait_path) => {
                let trait_def = self.tcx.resolve_trait(trait_path.tcx_id);
                if trait_def.attrs.disable {
                    self.errors.push_error(format!(
                        "[.NET backend] parameter `{arg_name}` uses disabled trait `{}`",
                        trait_def.name
                    ));
                    return None;
                }
                let Some(lowered) = self.lookup_valid_trait(trait_path.tcx_id) else {
                    self.errors.push_error(format!(
                        "[.NET backend] parameter `{arg_name}` uses trait `{}` which was rejected \
                         during generation",
                        trait_def.name
                    ));
                    return None;
                };
                let local_name = Self::unique_local_name(
                    used_local_names,
                    format!("{}Trait", input_context.local_base()),
                );
                InputLowering {
                    raw_param: format!("DiplomatTraitStruct_{} {raw_name}", lowered.stem),
                    idiomatic_param: format!("{} {arg_name}", lowered.interface_name),
                    validation_statement: Some(format!(
                        "if ({arg_name} == null) throw new ArgumentNullException(nameof({arg_name}));"
                    )),
                    trait_binding: Some(TraitBinding {
                        local_name,
                        create_expr: format!("Trait_{}.Create({arg_name})", lowered.stem),
                        stem: lowered.stem,
                    }),
                    // No `accessor_value`: a trait object cannot back a property setter.
                    ..Default::default()
                }
            }
            hir::Type::Enum(enum_path) => {
                // Enums cross the FFI boundary by value as their underlying
                // integer discriminant. The raw extern and the idiomatic
                // surface both take the enum type directly; no marshalling
                // glue needed.
                let ty = self.enum_name(enum_path);
                InputLowering {
                    raw_param: format!("{ty} {raw_name}"),
                    idiomatic_param: format!("{ty} {arg_name}"),
                    raw_call_arg: arg_name.to_string(),
                    accessor_value: Some(AccessorValue::plain(AccessorMarshal::Enum(ty))),
                    ..Default::default()
                }
            }
            hir::Type::Struct(struct_path) => {
                // Struct-by-value param: the raw extern takes the
                // `[StructLayout(Sequential)]` mirror (bare name — the
                // extern itself is declared inside `{namespace}.Raw`, so
                // there's no `Raw.` prefix). The idiomatic surface takes
                // the wrapper struct; bridge via `.AsFFI()`, which the
                // struct codegen always emits.
                let ty = self.struct_name(struct_path);
                InputLowering {
                    raw_param: format!("{ty} {raw_name}"),
                    idiomatic_param: format!("{ty} {arg_name}"),
                    raw_call_arg: format!("{arg_name}.AsFFI()"),
                    accessor_value: Some(AccessorValue::plain(AccessorMarshal::Struct(ty))),
                    ..Default::default()
                }
            }
            other => {
                self.errors.push_error(format!(
                    "[.NET backend] method input type not yet supported: {other:?}"
                ));
                return None;
            }
        })
    }

    fn lower_slice_input(
        &self,
        input_context: MethodInputContext<'tcx>,
        slice: &hir::Slice<hir::InputOnly>,
        borrow_info: ParamBorrowInfo<'tcx>,
        in_accessor: bool,
        is_optional: bool,
    ) -> Option<InputLowering> {
        let arg_name = input_context.local_name();
        let raw_name = input_context.raw_name();
        if is_optional && matches!(borrow_info, ParamBorrowInfo::BorrowedSlice) {
            self.errors.push_error(format!(
                "[.NET backend] optional slice parameter `{arg_name}` borrowed by the output is not yet supported"
            ));
            return None;
        }
        let lowering = match slice {
            hir::Slice::Str(maybe_static, string_encoding) => match maybe_static {
                Some(lifetime) => match lifetime {
                    hir::MaybeStatic::Static => {
                        self.errors.push_error(
                            "[.NET backend] `&'static str` parameters not yet supported"
                                .to_string(),
                        );
                        return None;
                    }
                    hir::MaybeStatic::NonStatic(_) => match string_encoding {
                        hir::StringEncoding::UnvalidatedUtf8 if !in_accessor => self
                            .lower_immutable_element_slice(
                                &input_context,
                                borrow_info,
                                ImmutableElementShape {
                                    element: BorrowedSpanElement::Byte,
                                    ptr_type: "byte",
                                    immutable_class: "DiplomatSliceU8",
                                    mutable_class: "DiplomatSliceU8",
                                },
                                hir::Mutability::Immutable,
                            )?,
                        // `&str` requires the caller to *guarantee*
                        // valid UTF-8 (UB on the Rust side otherwise —
                        // see the doc comment on `StringEncoding::Utf8`),
                        // so this can't be reshaped to a raw `byte[]`
                        // like `UnvalidatedUtf8` below: a careless
                        // caller could then hand Rust invalid UTF-8.
                        // `Encoding.UTF8.GetBytes` on a real C# `string`
                        // is the only thing that can make that
                        // guarantee, so the transcode-copy stays —
                        // routed through the explicitly-named
                        // `Diplomat.Utf8.Clone` instead of inlining the
                        // BCL call, so the allocation is visible.
                        hir::StringEncoding::Utf8 | hir::StringEncoding::UnvalidatedUtf8 => {
                            let base = input_context.local_base();
                            let ptr = self.slice_local_name(base, "Ptr");
                            let bytes = self.slice_local_name(base, "Bytes");
                            InputLowering {
                                raw_param: format!("DiplomatSliceU8 {raw_name}"),
                                idiomatic_param: format!("string {arg_name}"),
                                raw_call_arg: format!(
                                    "new DiplomatSliceU8 {{ Ptr = {ptr}, Len = (nuint){bytes}{}.Length }}",
                                    if is_optional { "!" } else { "" }
                                ),
                                // `&str` is non-optional on the Rust
                                // side, so a null string is a contract
                                // violation. Surface `ArgumentNullException`
                                // naming the actual parameter — without this,
                                // `Utf8.Clone(null)` throws with its own
                                // internal param name (`"value"`). The
                                // template emits validation before to-bytes.
                                validation_statement: Some(format!(
                                    "if ({arg_name} == null) throw new ArgumentNullException(nameof({arg_name}));"
                                )),
                                borrow_declaration: None,
                                borrow_statement: None,
                                borrow_lease: None,
                                to_bytes_statement: Some(if is_optional {
                                    format!("byte[]? {bytes} = {arg_name} == null ? null : Diplomat.Utf8.Clone({arg_name});")
                                } else {
                                    format!("byte[] {bytes} = Diplomat.Utf8.Clone({arg_name});")
                                }),
                                // FIXME: an empty string yields a zero-length
                                // `byte[]`, and `fixed` on an empty array binds
                                // a null pointer — so Rust receives
                                // `{ Ptr = null, Len = 0 }`. Diplomat's C ABI
                                // tolerates `(null, 0)` today (it only reads the
                                // pointer when `Len > 0`), but a strictly-correct
                                // binding would hand over a non-null dangling
                                // pointer for the empty case.
                                fix_statement: Some(format!(
                                    "fixed (byte* {ptr} = {bytes})"
                                )),
                                accessor_value: Some(AccessorValue::plain(
                                    match string_encoding {
                                        hir::StringEncoding::Utf8 => {
                                            AccessorMarshal::ValidatedUtf8Param
                                        }
                                        _ => AccessorMarshal::UnvalidatedUtf8Param,
                                    },
                                )),
                                callback_delegate: None,
                                keep_alive_target: None,
                                borrowed_slice_pin: None,
                                callback_binding: None,
                                trait_binding: None,
                            }
                        }
                        hir::StringEncoding::UnvalidatedUtf16 => {
                            // A C# `string` is already a flat UTF-16
                            // buffer — `fixed` pins it directly with no
                            // allocation, unlike the UTF-8 arm above
                            // which must transcode first. Bonus: `fixed`
                            // on a C# string (even `""`) always yields a
                            // valid pointer to its null terminator, so
                            // the empty-string dangling-pointer FIXME
                            // above doesn't apply here.
                            let base = input_context.local_base();
                            let ptr = self.slice_local_name(base, "Ptr");

                            if matches!(borrow_info, ParamBorrowInfo::BorrowedSlice) {
                                if let Some(reason) =
                                    self.callback_aliasing_reason(input_context.method().method())
                                {
                                    self.errors.push_error(format!(
                                        "[.NET backend] parameter `{arg_name}` pins a \
                                         `ReadOnlyMemory<char>` (which can wrap a mutable `char[]`) \
                                         in a method that may invoke a C# callback or trait (via \
                                         {reason}); mutating the backing array from inside the \
                                         callback causes Rust aliasing UB. Pass an opaque buffer \
                                         (guarded by RustHandle borrow leases) instead, or disable \
                                         this method for .NET."
                                    ));
                                    return None;
                                }
                                let pin = self.slice_local_name(base, "Pin");
                                InputLowering {
                                    raw_param: format!("DiplomatSliceU16 {raw_name}"),
                                    idiomatic_param: format!(
                                        "ReadOnlyMemory<char> {arg_name}"
                                    ),
                                    raw_call_arg: format!(
                                        "new DiplomatSliceU16 {{ Ptr = (char*){pin}.Pointer, Len = (nuint){arg_name}.Length }}"
                                    ),
                                    borrowed_slice_pin: Some(SlicePin {
                                        arg_name: arg_name.to_string(),
                                        pin_local: pin,
                                    }),
                                    accessor_value: Some(AccessorValue::plain(
                                        AccessorMarshal::PinnedMemoryParam(
                                            BorrowedSpanElement::Char,
                                        ),
                                    )),
                                    ..Default::default()
                                }
                            } else {
                                InputLowering {
                                    raw_param: format!("DiplomatSliceU16 {raw_name}"),
                                    idiomatic_param: format!("string {arg_name}"),
                                    raw_call_arg: format!(
                                        "new DiplomatSliceU16 {{ Ptr = {ptr}, Len = (nuint){arg_name}.Length }}"
                                    ),
                                    validation_statement: Some(format!(
                                        "if ({arg_name} == null) throw new ArgumentNullException(nameof({arg_name}));"
                                    )),
                                    fix_statement: Some(format!(
                                        "fixed (char* {ptr} = {arg_name})"
                                    )),
                                    accessor_value: Some(AccessorValue::plain(
                                        AccessorMarshal::Utf16Param,
                                    )),
                                    ..Default::default()
                                }
                            }
                        }
                        other => {
                            self.errors.push_error(format!(
                                "[.NET backend] string encoding not yet supported: {other:?}"
                            ));
                            return None;
                        }
                    },
                },
                None => {
                    self.errors.push_error(
                        "[.NET backend] `&str` parameter without a tracked lifetime is \
                         not yet supported"
                            .to_string(),
                    );
                    return None;
                }
            },
            hir::Slice::Primitive(maybe_own, primitive_type) => match primitive_type {
                hir::PrimitiveType::Byte
                | hir::PrimitiveType::Int(hir::IntType::U8 | hir::IntType::U32) => {
                    let MaybeOwn::Borrow(borrow) = maybe_own else {
                        self.errors.push_error(format!(
                            "[.NET backend] owned primitive slice not yet supported: \
                             {primitive_type:?} : {maybe_own:?}"
                        ));
                        return None;
                    };

                    let (element, ptr_type, immutable_class, mutable_class) = match primitive_type {
                        hir::PrimitiveType::Byte | hir::PrimitiveType::Int(hir::IntType::U8) => (
                            BorrowedSpanElement::Byte,
                            "byte",
                            "DiplomatSliceU8",
                            "DiplomatSliceMutU8",
                        ),
                        hir::PrimitiveType::Int(hir::IntType::U32) => (
                            BorrowedSpanElement::UInt32,
                            "uint",
                            "DiplomatSliceU32",
                            "DiplomatSliceMutU32",
                        ),
                        _ => unreachable!(),
                    };

                    self.lower_immutable_element_slice(
                        &input_context,
                        borrow_info,
                        ImmutableElementShape {
                            element,
                            ptr_type,
                            immutable_class,
                            mutable_class,
                        },
                        borrow.mutability,
                    )?
                }
                hir::PrimitiveType::Int(int_type) => {
                    self.errors.push_error(format!(
                        "[.NET backend] primitive slice not yet supported: \
                         {int_type:?} : {maybe_own:?}"
                    ));
                    return None;
                }
                other => {
                    self.errors.push_error(format!(
                        "[.NET backend] primitive slice element type not yet supported: \
                         {other:?} : {maybe_own:?}"
                    ));
                    return None;
                }
            },
            hir::Slice::Strs(enc) => {
                self.errors.push_error(format!(
                    "[.NET backend] string-slice parameter (`&[&str]`) not yet supported: \
                     encoding {enc:?}"
                ));
                return None;
            }
            hir::Slice::Struct(maybe_own, _) => {
                self.errors.push_error(format!(
                    "[.NET backend] struct-slice parameter not yet supported: \
                     ownership {maybe_own:?}"
                ));
                return None;
            }
            other => {
                self.errors.push_error(format!(
                    "[.NET backend] slice parameter shape not yet supported: {other:?}"
                ));
                return None;
            }
        };

        Some(if is_optional {
            self.optionalize(lowering, arg_name)?
        } else {
            lowering
        })
    }

    fn optionalize(&self, mut l: InputLowering, arg_name: &str) -> Option<InputLowering> {
        let (slice_class, raw_name) = l.raw_param.split_once(' ')?;
        let slice_class: &'static str = match slice_class {
            "DiplomatSliceU8" => "DiplomatSliceU8",
            "DiplomatSliceMutU8" => "DiplomatSliceMutU8",
            "DiplomatSliceU16" => "DiplomatSliceU16",
            "DiplomatSliceU32" => "DiplomatSliceU32",
            "DiplomatSliceMutU32" => "DiplomatSliceMutU32",
            other => {
                self.errors.push_error(format!(
                    "[.NET backend] optional slice of `{other}` not yet supported"
                ));
                return None;
            }
        };
        self.option_slice_registry.borrow_mut().insert(slice_class);
        let option_class = format!("DiplomatOption{}", &slice_class["Diplomat".len()..]);

        let (ty, name) = l.idiomatic_param.rsplit_once(' ')?;
        l.raw_param = format!("{option_class} {raw_name}");
        l.idiomatic_param = format!("{ty}? {name}");
        l.raw_call_arg = format!(
            "{arg_name} == null ? {option_class}.None : {option_class}.Some({})",
            l.raw_call_arg
        );
        l.validation_statement = None; // null is allowed now
        l.accessor_value = None; // setters are rejected before we get here
        Some(l)
    }

    pub(super) fn enum_valid_variants(
        &self,
        enum_path: &hir::EnumPath,
        context_desc: &str,
    ) -> Option<(String, Vec<String>)> {
        let def = enum_path.resolve(self.tcx);
        if def.attrs.disable {
            self.errors.push_error(format!(
                "[.NET backend] {context_desc} references disabled enum `{}`",
                def.name
            ));
            return None;
        }
        let enum_name = self.enum_name(enum_path);
        let variants = def
            .variants
            .iter()
            .map(|v| format!("{enum_name}.{}", self.formatter.fmt_enum_variant(v)))
            .collect();
        Some((enum_name, variants))
    }

    pub(super) fn validate_struct_for_callback(
        &self,
        struct_def: &'tcx hir::StructDef,
        struct_name: &str,
        context_desc: &str,
    ) -> Option<Vec<CallbackEnumFieldCheck>> {
        if struct_def.attrs.disable {
            self.errors.push_error(format!(
                "[.NET backend] {context_desc} references disabled struct `{struct_name}`"
            ));
            return None;
        }
        if struct_def.fields.is_empty() {
            self.errors.push_error(format!(
                "[.NET backend] {context_desc} cannot pass zero-sized struct `{struct_name}` by value"
            ));
            return None;
        }
        let mut enum_checks = Vec::new();
        for field in &struct_def.fields {
            match &field.ty {
                hir::Type::Primitive(p) => {
                    self.lower_primitive(p)?;
                }
                hir::Type::Enum(enum_path) => {
                    let (_, valid_variants) = self.enum_valid_variants(enum_path, context_desc)?;
                    let field_name = self
                        .formatter
                        .fmt_field_name(field.name.as_str())
                        .into_owned();
                    enum_checks.push(CallbackEnumFieldCheck {
                        field_name,
                        valid_variants,
                    });
                }
                other => {
                    self.errors.push_error(format!(
                        "[.NET backend] {context_desc} uses struct `{struct_name}` whose field \
                         `{}` has unsupported type `{other:?}`",
                        field.name
                    ));
                    return None;
                }
            }
        }
        Some(enum_checks)
    }

    pub(super) fn lower_borrowed_slice_callback_param(
        &self,
        slice: &hir::Slice<hir::OutputOnly>,
        raw_name: &str,
        context: &str,
    ) -> Option<(String, &'static str, String, bool)> {
        match slice {
            hir::Slice::Str(Some(_), hir::StringEncoding::Utf8) => {
                let span_expr = format!(
                    "{raw_name}.Len == 0 ? ReadOnlySpan<byte>.Empty : new ReadOnlySpan<byte>({raw_name}.Ptr, checked((int){raw_name}.Len))"
                );
                Some((
                    "DiplomatUtf8Span".to_string(),
                    "DiplomatSliceU8",
                    format!("new DiplomatUtf8Span({span_expr})"),
                    true,
                ))
            }
            hir::Slice::Str(Some(_), hir::StringEncoding::UnvalidatedUtf8) => Some((
                "ReadOnlySpan<byte>".to_string(),
                "DiplomatSliceU8",
                format!(
                    "{raw_name}.Len == 0 ? ReadOnlySpan<byte>.Empty : new ReadOnlySpan<byte>({raw_name}.Ptr, checked((int){raw_name}.Len))"
                ),
                false,
            )),
            hir::Slice::Str(Some(_), hir::StringEncoding::UnvalidatedUtf16) => Some((
                "ReadOnlySpan<char>".to_string(),
                "DiplomatSliceU16",
                format!(
                    "{raw_name}.Len == 0 ? ReadOnlySpan<char>.Empty : new ReadOnlySpan<char>({raw_name}.Ptr, checked((int){raw_name}.Len))"
                ),
                false,
            )),
            hir::Slice::Primitive(MaybeOwn::Borrow(borrow), prim)
                if borrow.mutability == hir::Mutability::Immutable =>
            {
                let (element, raw, ptr) = match self.lower_primitive(prim)? {
                    DotnetPrimitives::Byte => ("byte", "DiplomatSliceU8", format!("{raw_name}.Ptr")),
                    // `DiplomatSliceU16` types its pointer for UTF-16 text.
                    DotnetPrimitives::UShort => (
                        "ushort",
                        "DiplomatSliceU16",
                        format!("(ushort*){raw_name}.Ptr"),
                    ),
                    DotnetPrimitives::UInt => ("uint", "DiplomatSliceU32", format!("{raw_name}.Ptr")),
                    other => {
                        self.errors.push_error(format!(
                            "[.NET backend] {context} takes an unsupported slice element type \
                             `{other}`; `&[u8]`, `&[u16]` and `&[u32]` are supported"
                        ));
                        return None;
                    }
                };
                let span = format!("ReadOnlySpan<{element}>");
                let managed_expr = format!(
                    "{raw_name}.Len == 0 ? {span}.Empty : new {span}({ptr}, checked((int){raw_name}.Len))"
                );
                Some((span, raw, managed_expr, false))
            }
            other => {
                self.errors.push_error(format!(
                    "[.NET backend] {context} takes an unsupported slice parameter `{other:?}`"
                ));
                None
            }
        }
    }

    pub(super) fn lower_owned_opaque_callback_param(
        &self,
        path: &hir::OpaquePath<hir::Optional, hir::MaybeOwn>,
        raw_name: String,
        managed_var: String,
        raw_var: String,
        context: &str,
    ) -> Option<(String, String, OwnedOpaqueParam)> {
        let opaque_def = path.resolve(self.tcx);
        let ty = self.opaque_name(path);
        if opaque_def.attrs.disable {
            self.errors.push_error(format!(
                "[.NET backend] {context} references disabled opaque `{ty}`"
            ));
            return None;
        }
        if path
            .lifetimes
            .lifetimes()
            .any(|l| !matches!(l, hir::MaybeStatic::Static))
        {
            self.errors.push_error(format!(
                "[.NET backend] {context} takes owned opaque `{ty}` carrying a non-`'static` \
                 borrow; C# owns the wrapper past the call return so the inner borrow cannot be \
                 kept valid"
            ));
            return None;
        }
        let raw_decl = format!("Raw.{ty}* {raw_name}");
        let is_optional = path.is_optional();
        let managed_ty = if is_optional {
            format!("{ty}?")
        } else {
            ty.clone()
        };
        let owned = OwnedOpaqueParam {
            wrapper_type: ty,
            managed_var,
            raw_var,
            raw_name,
            is_optional,
        };
        Some((managed_ty, raw_decl, owned))
    }

    fn lower_callback_value(
        &self,
        ty: &hir::Type<hir::InputOnly>,
        arg_name: &str,
    ) -> Option<(CallbackValue, DotnetReturnType)> {
        match ty {
            hir::Type::Primitive(p) => {
                let primitive = self.lower_primitive(p)?;
                Some((
                    CallbackValue::Primitive(primitive),
                    DotnetReturnType::Primitive(primitive),
                ))
            }
            hir::Type::Enum(path) => {
                let (name, valid_variants) =
                    self.enum_valid_variants(path, &format!("callback `{arg_name}` return"))?;
                Some((
                    CallbackValue::Enum {
                        name: name.clone(),
                        valid_variants,
                    },
                    DotnetReturnType::Enum(name),
                ))
            }
            hir::Type::Struct(path) => {
                let struct_def = path.resolve(self.tcx);
                let name = self.struct_name(path);
                let enum_field_checks = self.validate_struct_for_callback(
                    struct_def,
                    &name,
                    &format!("callback `{arg_name}` return"),
                )?;
                Some((
                    CallbackValue::Struct {
                        name: name.clone(),
                        enum_field_checks,
                    },
                    DotnetReturnType::Struct(name),
                ))
            }
            other => {
                self.errors.push_error(format!(
                    "[.NET backend] callback `{arg_name}` returns a type that is not supported \
                     yet; a callback can return `Result<T, E>` where `T` is `()`, a primitive, an \
                     enum, or a non-zero-sized struct. Found: {other:?}"
                ));
                None
            }
        }
    }

    fn lower_callback_input(
        &self,
        input_context: MethodInputContext<'tcx>,
        callback: &hir::Callback,
        used_local_names: &mut BTreeSet<String>,
    ) -> Option<InputLowering> {
        let arg_name = input_context.local_name();
        let raw_name = input_context.raw_name();

        let (ok, ok_ret_ty, err_enum_path) = match &*callback.output {
            hir::ReturnType::Fallible(ok_ty, Some(hir::Type::Enum(err_enum))) => {
                let (ok, ok_ret_ty) = match ok_ty {
                    hir::SuccessType::Unit => (None, DotnetReturnType::Unit),
                    hir::SuccessType::OutType(ty) => {
                        let (value, ret_ty) = self.lower_callback_value(ty, arg_name)?;
                        (Some(value), ret_ty)
                    }
                    other => {
                        self.errors.push_error(format!(
                            "[.NET backend] callback `{arg_name}` returns an unsupported `Result` \
                             success type: {other:?}"
                        ));
                        return None;
                    }
                };
                (ok, ok_ret_ty, err_enum)
            }
            other => {
                self.errors.push_error(format!(
                    "[.NET backend] callback `{arg_name}` must return `Result<T, E>` where `E` is \
                     an enum with a `#[diplomat::attr(*, ffi_error)]` variant. Found: {other:?}"
                ));
                return None;
            }
        };

        let (_, error_enum_valid_variants) =
            self.enum_valid_variants(err_enum_path, &format!("callback `{arg_name}` error"))?;
        let error_type = DotnetErrorType::enum_error(err_enum_path, self);
        let Some((error_enum_type, ffi_error_variant)) = error_type
            .ffi_error_variant()
            .map(|(e, v)| (e.to_string(), v.to_string()))
        else {
            self.errors.push_error(format!(
                "[.NET backend] callback `{arg_name}` error enum `{error_type}` must mark one \
                 variant with `#[diplomat::attr(*, ffi_error)]`"
            ));
            return None;
        };
        let exception_name = error_type.exception_name(self.exception_trim_suffix);
        let result = DotnetResult::new(
            self.namespace.to_string(),
            ok_ret_ty,
            error_type,
            exception_name.clone(),
        );
        let raw_result_type = result.result_struct_name.to_string();

        let mut delegate_args = Vec::new();
        let mut params = Vec::new();
        let mut takes_span = false;
        let mut uses_utf8_span = false;
        for (index, param) in callback.params.iter().enumerate() {
            let name = format!("arg{index}");
            let mut param_needs_unsafe = false;
            let mut owned_opaque = None;
            let (delegate_arg, raw_decl, managed_expr) = match &param.ty {
                hir::Type::Primitive(p) => {
                    let primitive = self.lower_primitive(p)?;
                    let raw_decl = if primitive.is_bool() {
                        format!("[MarshalAs(UnmanagedType.U1)] bool {name}")
                    } else {
                        format!("{primitive} {name}")
                    };
                    (primitive.to_string(), raw_decl, name)
                }
                hir::Type::Enum(path) => {
                    let (ty, _) = self
                        .enum_valid_variants(path, &format!("callback `{arg_name}` parameter"))?;
                    let raw_decl = format!("{ty} {name}");
                    (ty, raw_decl, name)
                }
                hir::Type::Struct(path) => match path.resolve(self.tcx) {
                    hir::ReturnableStructDef::Struct(def) => {
                        let ty = self.returnable_struct_name(path)?;
                        self.validate_struct_for_callback(
                            def,
                            &ty,
                            &format!("callback `{arg_name}` parameter"),
                        )?;
                        let raw_decl = format!("Raw.{ty} {name}");
                        let managed_expr = format!("{ty}.FromFFI({name})");
                        (ty, raw_decl, managed_expr)
                    }
                    hir::ReturnableStructDef::OutStruct(def) => {
                        self.errors.push_error(format!(
                            "[.NET backend] callback `{arg_name}` takes unsupported out-struct \
                             parameter `{}`",
                            def.name
                        ));
                        return None;
                    }
                    _ => {
                        self.errors.push_error(format!(
                            "[.NET backend] callback `{arg_name}` takes unsupported struct \
                             parameter"
                        ));
                        return None;
                    }
                },
                hir::Type::Slice(slice) => {
                    let (delegate_arg, raw, managed_expr, param_uses_utf8_span) = self
                        .lower_borrowed_slice_callback_param(
                            slice,
                            &name,
                            &format!("callback `{arg_name}`"),
                        )?;
                    uses_utf8_span |= param_uses_utf8_span;
                    takes_span = true;
                    param_needs_unsafe = true;
                    (delegate_arg, format!("{raw} {name}"), managed_expr)
                }
                hir::Type::Opaque(path) if path.is_owned() => {
                    let managed_var = format!("managedArg{index}");
                    let (delegate_arg, raw_decl, owned) = self.lower_owned_opaque_callback_param(
                        path,
                        name,
                        managed_var.clone(),
                        format!("rawArg{index}"),
                        &format!("callback `{arg_name}`"),
                    )?;
                    owned_opaque = Some(owned);
                    (delegate_arg, raw_decl, managed_var)
                }
                other => {
                    self.errors.push_error(format!(
                        "[.NET backend] callback `{arg_name}` takes a parameter type that is \
                         not supported yet. Found: {other:?}"
                    ));
                    return None;
                }
            };
            delegate_args.push(delegate_arg);
            params.push(DotnetCallbackParam {
                raw_decl,
                managed_expr,
                needs_unsafe: param_needs_unsafe || owned_opaque.is_some(),
                owned_opaque,
            });
        }

        let ret = ok.as_ref().map(CallbackValue::managed_type);
        let mut callback_delegate = None;
        // The name a caller writes, and the same type as the trampoline sees it
        // from the `Diplomat` namespace.
        let (delegate_type, qualified_delegate_type) = if takes_span {
            let delegate_name = format!(
                "{}{}Callback",
                input_context
                    .method()
                    .method()
                    .name
                    .as_str()
                    .to_upper_camel_case(),
                input_context.rust_ident().to_upper_camel_case()
            );
            let delegate_params: Vec<String> = delegate_args
                .iter()
                .enumerate()
                .map(|(index, ty)| format!("{ty} arg{index}"))
                .collect();
            callback_delegate = Some(CallbackDelegate {
                name: delegate_name.clone(),
                declaration: format!(
                    "public delegate {} {delegate_name}({});",
                    ret.as_deref().unwrap_or("void"),
                    delegate_params.join(", ")
                ),
            });
            let owner = self.formatter.fmt_type_name(input_context.method().owner());
            let qualified = format!("global::{}.{owner}.{delegate_name}", self.namespace);
            (delegate_name, qualified)
        } else {
            // `Func` and `Action` stop at 16 parameters.
            if delegate_args.len() > 16 {
                self.errors.push_error(format!(
                    "[.NET backend] callback `{arg_name}` takes {} parameters; at most 16 are \
                     supported",
                    delegate_args.len()
                ));
                return None;
            }
            let delegate_type = match ret {
                None if delegate_args.is_empty() => "Action".to_string(),
                None => format!("Action<{}>", delegate_args.join(", ")),
                Some(ret) => {
                    delegate_args.push(ret);
                    format!("Func<{}>", delegate_args.join(", "))
                }
            };
            (delegate_type.clone(), delegate_type)
        };
        let callback_name = format!(
            "Callback_{}_{}",
            input_context.method().method_abi_name(),
            input_context.rust_ident()
        );
        self.result_struct_registry
            .borrow_mut()
            .insert(result.key(), result);
        self.callback_struct_registry.borrow_mut().insert(
            callback_name.clone(),
            DotnetCallback {
                namespace: self.namespace.to_string(),
                name: callback_name.clone(),
                delegate_type: qualified_delegate_type,
                uses_utf8_span,
                ok,
                raw_result_type,
                exception_name,
                error_enum_type,
                error_enum_valid_variants,
                ffi_error_variant,
                params,
            },
        );

        let local_name = Self::unique_local_name(
            used_local_names,
            format!("{}Callback", input_context.local_base()),
        );

        Some(InputLowering {
            raw_param: format!("DiplomatCallback {raw_name}"),
            idiomatic_param: format!("{delegate_type} {arg_name}"),
            validation_statement: Some(format!(
                "if ({arg_name} == null) throw new ArgumentNullException(nameof({arg_name}));"
            )),
            callback_delegate,
            callback_binding: Some(CallbackBinding {
                local_name,
                create_expr: format!("{callback_name}.Create({arg_name})"),
            }),
            // No `accessor_value`: a delegate has no property marshal, so a
            // setter taking a callback is refused rather than given one.
            ..Default::default()
        })
    }
}
