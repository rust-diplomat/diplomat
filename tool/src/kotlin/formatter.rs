use diplomat_core::hir::{
    self,
    borrowing_param::{LifetimeEdge, LifetimeEdgeKind},
    Attrs, DefaultArgValue, Docs, DocsTypeReferenceSyntax, DocsUrlGenerator, EnumVariant,
    FloatType, IntSizeType, IntType, LifetimeEnv, MaybeStatic, PrimitiveType, Slice,
    StringEncoding, StructPathLike, TraitId, TyPosition, Type, TypeContext, TypeId,
};
use heck::ToLowerCamelCase;
use std::collections::HashSet;
use std::sync::LazyLock;
use std::{borrow::Cow, iter::once};

/// This type mediates all formatting
pub(super) struct KotlinFormatter<'tcx> {
    tcx: &'tcx TypeContext,
    strip_prefix: Option<String>,
    /// For generating doc.rs links
    docs_url_gen: &'tcx DocsUrlGenerator,
}

static INVALID_METHOD_NAMES: LazyLock<HashSet<&str>> = LazyLock::new(|| {
    [
        "new", "static", "default", "private", "internal", "toString",
    ]
    .iter()
    .copied()
    .collect()
});
static KEYWORDS: LazyLock<HashSet<&str>> = LazyLock::new(|| {
    [
        "as",
        "break",
        "class",
        "continue",
        "do",
        "else",
        "false",
        "for",
        "fun",
        "if",
        "in",
        "interface",
        "is",
        "null",
        "object",
        "package",
        "return",
        "super",
        "this",
        "throw",
        "true",
        "try",
        "typealias",
        "typeof",
        "val",
        "var",
        "when",
        "while",
    ]
    .iter()
    .copied()
    .collect()
});

const DISALLOWED_CORE_TYPES: &[&str] = &["Object", "String"];

impl<'tcx> KotlinFormatter<'tcx> {
    pub fn new(
        tcx: &'tcx TypeContext,
        strip_prefix: Option<String>,
        docs_url_gen: &'tcx DocsUrlGenerator,
    ) -> Self {
        Self {
            tcx,
            strip_prefix,
            docs_url_gen,
        }
    }

    pub fn fmt_void(&self) -> &'static str {
        "Unit"
    }

    pub fn fmt_primitive_to_native_conversion(
        &self,
        name: &str,
        prim: PrimitiveType,
        is_param: bool,
    ) -> String {
        match prim {
            // parameters are bool, but for struct fields we use Byte
            PrimitiveType::Bool if !is_param => format!("if ({name}) 1 else 0"),
            PrimitiveType::Int(IntType::U8) => format!("FFIUint8({name})"),
            PrimitiveType::Int(IntType::U16) => format!("FFIUint16({name})"),
            PrimitiveType::Int(IntType::U32) => format!("FFIUint32({name})"),
            PrimitiveType::Int(IntType::U64) => format!("FFIUint64({name})"),
            PrimitiveType::IntSize(IntSizeType::Usize) => format!("FFISizet({name})"),
            PrimitiveType::IntSize(IntSizeType::Isize) => format!("FFIIsizet({name})"),
            PrimitiveType::Int128(_) => panic!("128 bit ints not supported"),
            _ => name.into(),
        }
    }

    pub fn fmt_string(&self) -> &'static str {
        "String"
    }

    pub fn fmt_docs(&self, docs: &Docs, attrs: &Attrs) -> String {
        let mut docs = docs
            .to_markdown(DocsTypeReferenceSyntax::SquareBrackets, self.docs_url_gen)
            .trim()
            .to_string();
        if attrs.unstable {
            if !docs.is_empty() {
                docs.push('\n');
                docs.push('\n');
            }
            docs.push_str("🚧 This API is unstable and may experience breaking changes outside major releases.");
            docs.push('\n');
        }
        docs
    }

    pub fn fmt_primitive_slice(&self, ty: PrimitiveType) -> String {
        format!("{}Array", self.fmt_primitive_as_kt(ty))
    }

    pub fn fmt_str_slices(&self) -> &'static str {
        "Array<String>"
    }

    pub fn fmt_primitive_as_ffi(&self, prim: PrimitiveType) -> &'static str {
        match prim {
            PrimitiveType::Bool => "Boolean",
            PrimitiveType::Char => "Int",
            PrimitiveType::Int(IntType::I8) | PrimitiveType::Ordering => "Byte",
            PrimitiveType::Int(IntType::I16) => "Short",
            PrimitiveType::Int(IntType::I32) => "Int",
            PrimitiveType::Int(IntType::I64) => "Long",
            PrimitiveType::Int(IntType::U8) => "FFIUint8",
            PrimitiveType::Int(IntType::U16) => "FFIUint16",
            PrimitiveType::Int(IntType::U32) => "FFIUint32",
            PrimitiveType::Int(IntType::U64) => "FFIUint64",
            PrimitiveType::Byte => "Byte",
            PrimitiveType::IntSize(IntSizeType::Isize) => "FFIIsizet",
            PrimitiveType::IntSize(IntSizeType::Usize) => "FFISizet",
            PrimitiveType::Float(FloatType::F32) => "Float",
            PrimitiveType::Float(FloatType::F64) => "Double",
            PrimitiveType::Int128(_) => panic!("i128 not supported in Kotlin"),
        }
    }

    pub fn fmt_primitive_as_kt(&self, prim: PrimitiveType) -> &'static str {
        match prim {
            PrimitiveType::Bool => "Boolean",
            PrimitiveType::Char => "Int",
            PrimitiveType::Int(IntType::I8) | PrimitiveType::Ordering => "Byte",
            PrimitiveType::Int(IntType::I16) => "Short",
            PrimitiveType::Int(IntType::I32) => "Int",
            PrimitiveType::Int(IntType::I64) => "Long",
            PrimitiveType::Int(IntType::U8) => "UByte",
            PrimitiveType::Int(IntType::U16) => "UShort",
            PrimitiveType::Int(IntType::U32) => "UInt",
            PrimitiveType::Int(IntType::U64) => "ULong",
            PrimitiveType::Byte => "Byte",
            PrimitiveType::IntSize(IntSizeType::Isize) => "Long",
            PrimitiveType::IntSize(IntSizeType::Usize) => "ULong",
            PrimitiveType::Float(FloatType::F32) => "Float",
            PrimitiveType::Float(FloatType::F64) => "Double",
            PrimitiveType::Int128(_) => panic!("i128 not supported in Kotlin"),
        }
    }

    /// Formats an explicit default argument as a literal of the type returned by
    /// [`Self::fmt_primitive_as_kt`]. Returns `None` if the value does not fit that type.
    pub fn fmt_primitive_default_arg(
        &self,
        prim: PrimitiveType,
        value: &DefaultArgValue,
    ) -> Option<String> {
        match (prim, value) {
            (PrimitiveType::Bool, DefaultArgValue::Bool(b)) => Some(b.to_string()),
            (PrimitiveType::Char, DefaultArgValue::Char(c)) => Some(u32::from(*c).to_string()),
            // Kotlin rejects literals that round to infinity.
            (PrimitiveType::Float(FloatType::F32), _) => {
                let (value, literal) = match value {
                    DefaultArgValue::Integer(i) => (*i as f32, format!("{:?}", *i as f32)),
                    // Keep all digits, so that the value is only rounded once, by Kotlin.
                    DefaultArgValue::Float(f) => (*f as f32, format!("{f:?}")),
                    _ => return None,
                };
                value.is_finite().then(|| format!("{literal}f"))
            }
            (PrimitiveType::Float(FloatType::F64), _) => {
                let value = match value {
                    DefaultArgValue::Integer(i) => *i as f64,
                    DefaultArgValue::Float(f) => *f,
                    _ => return None,
                };
                value.is_finite().then(|| format!("{value:?}"))
            }
            // `Byte` is signed in Kotlin.
            (PrimitiveType::Byte, DefaultArgValue::Integer(i)) => {
                u8::try_from(*i).ok().map(|i| (i as i8).to_string())
            }
            (PrimitiveType::Int(_) | PrimitiveType::IntSize(_), DefaultArgValue::Integer(i)) => {
                let (min, max, suffix) = match self.fmt_primitive_as_kt(prim) {
                    "Byte" => (i8::MIN.into(), i8::MAX.into(), ""),
                    "Short" => (i16::MIN.into(), i16::MAX.into(), ""),
                    "Int" => (i32::MIN.into(), i32::MAX.into(), ""),
                    // Kotlin parses the minus sign separately, and the rest does not fit a `Long`.
                    "Long" if *i == i64::MIN.into() => return Some("Long.MIN_VALUE".into()),
                    "Long" => (i64::MIN.into(), i64::MAX.into(), ""),
                    "UByte" => (0, u8::MAX.into(), "u"),
                    "UShort" => (0, u16::MAX.into(), "u"),
                    "UInt" => (0, u32::MAX.into(), "u"),
                    "ULong" => (0, u64::MAX.into(), "u"),
                    _ => return None,
                };
                (min..=max).contains(i).then(|| format!("{i}{suffix}"))
            }
            _ => None,
        }
    }

    pub fn fmt_char_as_string_literal(&self, c: char) -> String {
        if c.is_ascii_alphanumeric() || c == ' ' {
            return format!("\"{c}\"");
        }
        let escaped: String = c
            .encode_utf16(&mut [0; 2])
            .iter()
            .map(|unit| format!("\\u{unit:04X}"))
            .collect();
        format!("\"{escaped}\"")
    }

    pub fn fmt_method_name<'a>(&self, method: &'a hir::Method) -> Cow<'a, str> {
        // TODO(#60): handle other keywords

        let name = method.name.as_str().to_lower_camel_case();
        let name = method.attrs.rename.apply(name.into());
        if INVALID_METHOD_NAMES.contains(&&*name) || KEYWORDS.contains(&&*name) {
            format!("{name}_").into()
        } else {
            name
        }
    }

    pub fn fmt_trait_method_name<'a>(&self, method: &'a hir::Callback) -> Cow<'a, str> {
        if method.name.is_none() {
            panic!("Trait methods need a name");
        }
        let name = method.name.clone().unwrap().as_str().to_lower_camel_case();
        let name = if let Some(attrs) = &method.attrs {
            attrs.rename.apply(name.into())
        } else {
            name.into()
        };
        if INVALID_METHOD_NAMES.contains(&&*name) || KEYWORDS.contains(&&*name) {
            format!("{name}_").into()
        } else {
            name
        }
    }

    pub fn fmt_param_name<'a>(&self, ident: &'a str) -> Cow<'tcx, str> {
        let name = ident.to_lower_camel_case();
        if KEYWORDS.contains(&*name) {
            format!("{name}_").into()
        } else {
            name.into()
        }
    }

    pub fn fmt_borrow<'a>(&self, edge: &LifetimeEdge<'a>) -> Cow<'a, str> {
        let LifetimeEdge {
            param_name,
            kind: ty,
            ..
        } = edge;
        // `this` is a special param and should not be formatted like a regular param
        let param_name = if param_name == "this" {
            param_name.into()
        } else {
            self.fmt_param_name(param_name)
        };
        match ty {
            LifetimeEdgeKind::OpaqueParam => format!("listOf({param_name})").into(),
            LifetimeEdgeKind::SliceParam => format!("listOf({param_name}SliceMemory.mem)").into(),
            LifetimeEdgeKind::StructLifetime(lt_env, lt, is_option) => {
                assert!(
                    !is_option,
                    "Kotlin backend doesn't support Option<T> for struct/enum/primitive T"
                );
                let lt = lt_env.fmt_lifetime(lt);
                format!("{param_name}.{lt}Edges()").into()
            }
            _ => panic!("unsupported lifetime kind"),
        }
    }

    pub fn fmt_field_name<'a>(&'a self, ident: &'a str) -> Cow<'tcx, str> {
        self.fmt_param_name(ident)
    }

    pub fn fmt_primitive_default(&self, prim: PrimitiveType) -> &'static str {
        match prim {
            PrimitiveType::Float(FloatType::F32) => "0.0F",
            PrimitiveType::Float(FloatType::F64) => "0.0",
            PrimitiveType::Int(IntType::U8) => "FFIUint8()",
            PrimitiveType::Int(IntType::U16) => "FFIUint16()",
            PrimitiveType::Int(IntType::U32) => "FFIUint32()",
            PrimitiveType::Int(IntType::U64) => "FFIUint64()",
            PrimitiveType::IntSize(IntSizeType::Usize) => "FFISizet()",
            PrimitiveType::IntSize(IntSizeType::Isize) => "FFIIsizet()",
            _ => "0",
        }
    }

    pub fn fmt_unsigned_primitive_ffi_cast(&self, prim: &PrimitiveType) -> &'static str {
        match prim {
            PrimitiveType::Int(IntType::U8) => "FFIUint8",
            PrimitiveType::Int(IntType::U16) => "FFIUint16",
            PrimitiveType::Int(IntType::U32) => "FFIUint32",
            PrimitiveType::Int(IntType::U64) => "FFIUint64",
            PrimitiveType::IntSize(IntSizeType::Usize) => "FFISizet",
            PrimitiveType::IntSize(IntSizeType::Isize) => "FFIIsizet",
            _ => "",
        }
    }

    /// This function formats a type to a default field value for use over FFI.
    ///
    /// `for_results` is whether this is in use in Result's FFI: Enums over FFI are all Ints, so we don't
    /// want to call type-specific stuff when generating generic Result wrappers.
    pub fn fmt_field_default<'a, P: TyPosition>(
        &'a self,
        ty: &'a Type<P>,
        for_results: bool,
    ) -> Cow<'tcx, str> {
        match ty {
            Type::Primitive(prim) => self.fmt_primitive_default(*prim).into(),
            Type::Opaque(op) => if op.is_optional() {
                "null"
            } else {
                "Pointer(0)" // Aren't these the same thing?
            }
            .into(),
            Type::Struct(s) => {
                let field_type_name = self.fmt_type_name(s.id());
                format!("{field_type_name}Native()").into()
            }
            Type::Enum(enum_def) => {
                let field_type_name = self.fmt_type_name(enum_def.id());
                if for_results {
                    "0".into()
                } else {
                    format!("{field_type_name}.default().toNative()").into()
                }
            }
            Type::Slice(_) => "Slice()".into(),
            Type::DiplomatOption(inner) => {
                let option_ty_name = self.fmt_struct_field_type_native(inner);
                format!("Option{option_ty_name}.none()").into()
            }
            ty => unreachable!("reached struct field that can't be handled: {ty:?}"),
        }
    }

    pub fn fmt_unsized_conversion(&self, prim: PrimitiveType, optional: bool) -> Cow<'_, str> {
        let optional_conversion = if optional { "?" } else { "" };
        match prim {
            PrimitiveType::Bool => format!("{optional_conversion} > 0").into(),
            PrimitiveType::Int(IntType::U8) => format!("{optional_conversion}.toUByte()").into(),
            PrimitiveType::Int(IntType::U16) => format!("{optional_conversion}.toUShort()").into(),
            PrimitiveType::Int(IntType::U32) => format!("{optional_conversion}.toUInt()").into(),
            PrimitiveType::Int(IntType::U64) => format!("{optional_conversion}.toULong()").into(),
            PrimitiveType::IntSize(IntSizeType::Usize) => {
                format!("{optional_conversion}.toULong()").into()
            }
            PrimitiveType::IntSize(IntSizeType::Isize) => {
                format!("{optional_conversion}.toLong()").into()
            }
            PrimitiveType::Int128(_) => panic!("Int128 not supported"),
            _ => "".into(),
        }
    }

    pub fn fmt_primitive_error_type(&self, prim: PrimitiveType) -> Cow<'_, str> {
        match prim {
            PrimitiveType::Bool => "BoolError".into(),
            PrimitiveType::Int(IntType::U8) => "UByteError".into(),
            PrimitiveType::Int(IntType::I8) | PrimitiveType::Ordering => "ByteError".into(),
            PrimitiveType::Int(IntType::U16) => "UShortError".into(),
            PrimitiveType::Int(IntType::I16) => "ShortError".into(),
            PrimitiveType::Int(IntType::U32) => "UIntError".into(),
            PrimitiveType::Int(IntType::I32) => "IntError".into(),
            PrimitiveType::Int(IntType::U64) => "ULongError".into(),
            PrimitiveType::Int(IntType::I64) => "LongError".into(),
            PrimitiveType::Byte => "ByteError".into(),
            PrimitiveType::IntSize(IntSizeType::Isize) => "LongError".into(),
            PrimitiveType::IntSize(IntSizeType::Usize) => "ULongError".into(),
            PrimitiveType::Float(FloatType::F32) => "FloatError".into(),
            PrimitiveType::Float(FloatType::F64) => "DoubleError".into(),
            PrimitiveType::Char => "CharError".into(),
            PrimitiveType::Int128(_) => panic!("i128 not supported in Kotlin"),
        }
    }

    /// Format the conversion of a struct field from native to Kotlin
    /// field_val is the struct field expression, or some other expression getting the
    /// value being converted.
    pub fn fmt_struct_field_native_to_kt<'a, P: TyPosition>(
        &'a self,
        field_val: &'a str,
        lifetime_env: &'a LifetimeEnv,
        ty: &'a Type<P>,
    ) -> Cow<'tcx, str> {
        match ty {
            Type::Primitive(prim) => {
                let maybe_unsized_conversion = self.fmt_unsized_conversion(*prim, false);
                format!("{field_val}{maybe_unsized_conversion}").into()
            }
            Type::Opaque(opaque) => {
                let is_owned = opaque.is_owned();
                let lt_list: String =
                    once("listOf()".to_string()) // we only support owned opaque types, so the self edges
                                     // should be empty
                        .chain(opaque.lifetimes.lifetimes().filter_map(|maybe_static_lt| match maybe_static_lt{
                            MaybeStatic::Static => None,
                            MaybeStatic::NonStatic(lt) => {
                                let lts = lifetime_env
                                    .all_longer_lifetimes(lt)
                                    .map(|longer_lt|  {
                                         let longer_lt = lifetime_env.fmt_lifetime(longer_lt);
                                         format!("{longer_lt}Edges")
                                    })
                                    .collect::<Vec<_>>();
                                 Some(if lts.is_empty() {
                                    "listOf()".into()
                                } else {
                                    lts.join("+")
                                })
                            }
                        }))
                        .collect::<Vec<_>>()
                        .join(", ");
                let ty_name =
                    self.fmt_type_name(ty.id().expect("Failed to get type id for opaque"));
                if opaque.is_optional() {
                    format!("{field_val}?.let {{ {ty_name}(it, {lt_list}, {is_owned}) }}")
                } else {
                    format!("{ty_name}({field_val}, {lt_list}, {is_owned})")
                }
                .into()
            }
            Type::Struct(strct) => {
                let ty_name =
                    self.fmt_type_name(ty.id().expect("Failed to get type id for opaque"));
                let lt_list: String = strct
                    .lifetimes()
                    .lifetimes()
                    .filter_map(|maybe_static_lt| match maybe_static_lt {
                        MaybeStatic::Static => None,
                        MaybeStatic::NonStatic(lt) => {
                            let lt_name = lifetime_env.fmt_lifetime(lt);
                            Some(format!("{lt_name}Edges"))
                        }
                    })
                    .fold(String::new(), |accum, new| format!("{accum}, {new}"));
                format!("{ty_name}.fromNative({field_val}{lt_list})").into()
            }
            Type::Enum(enum_path) => {
                let field_type_name = self.fmt_type_name(enum_path.id());
                format!("{field_type_name}.fromNative({field_val})").into()
            }
            Type::Slice(Slice::Primitive(_, prim)) => format!(
                "PrimitiveArrayTools.get{}Array({field_val})",
                self.fmt_primitive_as_kt(*prim)
            )
            .into(),
            Type::Slice(Slice::Str(_, StringEncoding::UnvalidatedUtf16)) => {
                format!("PrimitiveArrayTools.getUtf16({field_val})").into()
            }
            Type::Slice(Slice::Str(_, _)) => {
                format!("PrimitiveArrayTools.getUtf8({field_val})").into()
            }
            Type::Slice(Slice::Strs(StringEncoding::UnvalidatedUtf16)) => {
                format!("PrimitiveArrayTools.getUt16s({field_val})").into()
            }
            Type::Slice(Slice::Strs(_)) => {
                format!("PrimitiveArrayTools.getUt16s({field_val})").into()
            }
            Type::DiplomatOption(ref inner) => {
                // Kotlin allows you to .map() an Option via `val?.let { it.foo() }` where `it` is an implicit lambda argument
                format!(
                    "{field_val}.option()?.let {{ {} }}",
                    self.fmt_struct_field_native_to_kt("it", lifetime_env, inner)
                )
                .into()
            }
            _ => todo!(),
        }
    }

    pub fn fmt_struct_field_type_kt<'a, P: TyPosition>(
        &'a self,
        ty: &'a Type<P>,
    ) -> Cow<'tcx, str> {
        match ty {
            Type::Primitive(prim) => self.fmt_primitive_as_kt(*prim).into(),
            Type::Opaque(op) => {
                // todo: optional
                let optional = if op.is_optional() { "?" } else { "" };
                format!(
                    "{}{optional}",
                    self.fmt_type_name(ty.id().expect("Failed to get type id for opaque"))
                )
                .into()
            }
            Type::Struct(_) => {
                self.fmt_type_name(ty.id().expect("Failed to get type id for struct"))
            }
            Type::Enum(_) => self.fmt_type_name(ty.id().expect("Failed to get type id for enum")),
            Type::Slice(Slice::Primitive(_, prim)) => {
                format!("{}Array", self.fmt_primitive_as_kt(*prim)).into()
            }
            Type::Slice(Slice::Str(_, _)) => "String".into(),
            Type::Slice(Slice::Strs(_)) => "List<String>".into(),
            Type::DiplomatOption(t) => format!("{}?", self.fmt_struct_field_type_kt(t)).into(),
            _ => todo!(),
        }
    }

    pub fn fmt_primitive_type_native(&self, prim: PrimitiveType) -> &'static str {
        match prim {
            PrimitiveType::Bool => "Byte",
            PrimitiveType::Int(IntType::U8) => "FFIUint8",
            PrimitiveType::Int(IntType::U16) => "FFIUint16",
            PrimitiveType::Int(IntType::U32) => "FFIUint32",
            PrimitiveType::Int(IntType::U64) => "FFIUint64",
            PrimitiveType::IntSize(IntSizeType::Usize) => "FFISizet",
            PrimitiveType::IntSize(IntSizeType::Isize) => "FFIIsizet",
            prim => self.fmt_primitive_as_ffi(prim),
        }
    }

    pub fn fmt_struct_field_type_native<'a, P: TyPosition>(
        &'a self,
        ty: &'a Type<P>,
    ) -> Cow<'tcx, str> {
        match ty {
            Type::Primitive(prim) => self.fmt_primitive_type_native(*prim).into(),
            Type::Opaque(op) => {
                let optional = if op.is_optional() { "?" } else { "" };
                format!("Pointer{optional}").into()
            }
            Type::Struct(s) => format!("{}Native", self.fmt_type_name(s.id())).into(),
            Type::Enum(_) => "Int".into(),
            Type::Slice(_) => "Slice".into(),
            Type::DiplomatOption(t) => {
                format!("Option{}", self.fmt_struct_field_type_native(t)).into()
            }
            ty => unreachable!("reached struct field that can't be handled: {ty:?}"),
        }
    }

    pub fn fmt_type_name(&self, id: TypeId) -> Cow<'tcx, str> {
        let resolved = self.tcx.resolve_type(id);

        let candidate: Cow<str> = if let Some(strip_prefix) = self.strip_prefix.as_ref() {
            resolved
                .name()
                .as_str()
                .strip_prefix(strip_prefix)
                .unwrap_or(resolved.name().as_str())
                .into()
        } else {
            resolved.name().as_str().into()
        };

        if DISALLOWED_CORE_TYPES.contains(&&*candidate) {
            panic!("{candidate:?} is not a valid Kotlin type name. Please rename.");
        }

        resolved.attrs().rename.apply(candidate)
    }

    pub fn fmt_trait_name(&self, id: TraitId) -> Cow<'tcx, str> {
        let resolved = self.tcx.resolve_trait(id);

        let candidate: Cow<str> = if let Some(strip_prefix) = self.strip_prefix.as_ref() {
            resolved
                .name
                .as_str()
                .strip_prefix(strip_prefix)
                .unwrap_or(resolved.name.as_str())
                .into()
        } else {
            resolved.name.as_str().into()
        };

        if DISALLOWED_CORE_TYPES.contains(&&*candidate) {
            panic!("{candidate:?} is not a valid Kotlin trait name. Please rename.");
        }

        resolved.attrs.rename.apply(candidate)
    }

    pub fn fmt_variant_name(&self, variant: &'tcx EnumVariant) -> Cow<'tcx, str> {
        let name = variant.name.as_str();

        if KEYWORDS.contains(&name) {
            panic!("{name:?} is not a valid Kotlin trait name. Please rename.");
        }

        variant.attrs.rename.apply(name.into())
    }
    pub fn fmt_nullable(&self, ident: &str) -> String {
        format!("{ident}?")
    }
}

#[cfg(test)]
pub mod test {
    use super::*;

    use proc_macro2::TokenStream;
    use quote::quote;
    use std::borrow::Cow;

    pub fn new_tcx(tk_stream: TokenStream) -> TypeContext {
        let file = syn::parse2::<syn::File>(tk_stream).expect("failed to parse item ");

        let mut attr_validator = hir::BasicAttributeValidator::new("kotlin_test");
        attr_validator.support = super::super::attr_support();

        match TypeContext::from_syn(
            &file,
            Default::default(),
            attr_validator,
            None,
            &diplomat_core::ast::SpanLocation::None,
        ) {
            Ok(context) => context,
            Err(e) => {
                for err in e {
                    eprintln!("{err}");
                }
                panic!("Failed to create context")
            }
        }
    }

    #[test]
    fn test_type_name() {
        let tk_stream = quote! {
            #[diplomat::bridge]
            mod ffi {
                #[diplomat::opaque]
                struct MyOpaqueStruct {
                    a: SomeExternalType
                }

                #[diplomat::opaque]
                struct StringWrapper(String);

                impl MyOpaqueStruct {
                    pub fn new() -> Box<MyOpaqueStruct> {
                        unimplemented!();
                    }

                    pub fn get_byte(&self) -> u8 {
                        unimplemented!()
                    }

                    pub fn get_string_wrapper(&self) -> Box<StringWrapper> {
                        unimplemented!()
                    }

                }

            }
        };
        let tcx = new_tcx(tk_stream);
        let docs_urls = std::collections::HashMap::new();
        let docs_generator = &diplomat_core::hir::DocsUrlGenerator::with_base_urls(None, docs_urls);
        let formatter = KotlinFormatter::new(&tcx, None, docs_generator);
        let opaques = tcx.opaques();
        assert!(!opaques.is_empty());
        let mut all_types = tcx.all_types();
        let (ty_id, _) = all_types.next().expect("Failed to get next type");

        assert_eq!(Cow::from("MyOpaqueStruct"), formatter.fmt_type_name(ty_id));

        let (ty_id, _) = all_types.next().expect("Failed to get next type");

        assert_eq!(Cow::from("StringWrapper"), formatter.fmt_type_name(ty_id));
    }
}
