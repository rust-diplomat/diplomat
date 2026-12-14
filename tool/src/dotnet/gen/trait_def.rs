//! Trait lowering and C# generation (`public interface`, `Raw.DiplomatTraitStruct_*`
//! with embedded `VTable`, and `Diplomat.Trait_*` static trampolines).

use std::collections::HashSet;

use askama::Template;
use diplomat_core::hir::{self, ReturnableStructDef, TraitDef, TraitId};

use super::callback::{enum_valid_expr, CallbackValue, OwnedOpaqueParam};
use super::fillable::{DotnetErrorType, DotnetResult};
use super::method::DotnetReturnType;
use super::ItemGenContext;

/// Reserved filenames emitted by the `.NET` runtime helper templates. A user
/// trait whose stem matches one of these would collide in `FileMap::add_file`.
const RESERVED_RUNTIME_STEMS: &[&str] = &[
    "BorrowLease",
    "Diplomat",
    "DiplomatBool",
    "DiplomatBorrowedSpan",
    "DiplomatCallback",
    "DiplomatOwnedSliceU8",
    "DiplomatPinnedMemory",
    "DiplomatSliceMutU32",
    "DiplomatSliceMutU8",
    "DiplomatSliceU16",
    "DiplomatSliceU32",
    "DiplomatSliceU8",
    "DiplomatTraitRuntime",
    "DiplomatUtf8Span",
    "DiplomatVoid",
    "DiplomatWrite",
    "NativeLib",
    "Raw",
    "RawRustVec",
    "RustHandle",
    "RustVec",
    "Utf8",
];

pub(super) fn is_reserved_runtime_stem(stem: &str) -> bool {
    RESERVED_RUNTIME_STEMS
        .iter()
        .any(|reserved| reserved.eq_ignore_ascii_case(stem))
}

const RESERVED_GENERATED_PREFIXES: &[&str] = &[
    "Callback_",
    "DiplomatOption",
    "DiplomatResult",
    "DiplomatTraitStruct_",
    "RawDiplomatTraitStruct_",
    "Trait_",
];

#[derive(Debug, Clone)]
pub(crate) struct LoweredTraitRef {
    pub(crate) stem: String,
    pub(crate) interface_name: String,
}

pub(crate) struct RenderedTrait {
    pub(crate) stem: String,
    pub(crate) uses_utf8_span: bool,
    pub(crate) uses_diplomat_void: bool,
    pub(crate) interface_content: String,
    pub(crate) raw_content: String,
    pub(crate) glue_content: String,
}

#[derive(Template)]
#[template(path = "dotnet/trait.interface.cs.jinja", escape = "none")]
struct TraitInterfaceTemplate<'a> {
    namespace: &'a str,
    interface_name: &'a str,
    uses_diplomat_namespace: bool,
    methods: &'a [DotnetTraitMethod],
}

#[derive(Template)]
#[template(path = "dotnet/trait.raw.cs.jinja", escape = "none")]
struct TraitRawTemplate<'a> {
    namespace: &'a str,
    stem: &'a str,
    methods: &'a [DotnetTraitMethod],
}

#[derive(Template)]
#[template(path = "dotnet/trait.glue.cs.jinja", escape = "none")]
struct TraitGlueTemplate<'a> {
    namespace: &'a str,
    stem: &'a str,
    interface_name: &'a str,
    methods: &'a [DotnetTraitMethod],
}

impl TraitGlueTemplate<'_> {
    fn needs_unsafe(&self) -> bool {
        self.methods
            .iter()
            .any(|m| m.params.iter().any(|p| p.needs_unsafe))
    }
}

struct DotnetTraitMethod {
    rust_name: String,
    interface_name: String,
    interface_return_type: String,
    interface_params: String,
    uses_utf8_span: bool,
    ok: Option<CallbackValue>,
    raw_result_type: String,
    exception_name: String,
    error_enum_type: String,
    ffi_error_variant: String,
    error_enum_valid_variants: Vec<String>,
    params: Vec<DotnetTraitParam>,
}

struct DotnetTraitParam {
    raw_decl: String,
    managed_expr: String,
    needs_unsafe: bool,
    owned_opaque: Option<OwnedOpaqueParam>,
}

impl DotnetTraitMethod {
    fn raw_params(&self) -> String {
        self.params
            .iter()
            .map(|p| format!(", {}", p.raw_decl))
            .collect()
    }

    fn owned_opaques(&self) -> Vec<&OwnedOpaqueParam> {
        self.params
            .iter()
            .filter_map(|p| p.owned_opaque.as_ref())
            .collect()
    }

    fn error_enum_valid_expr(&self, expr: &str) -> String {
        enum_valid_expr(expr, &self.error_enum_valid_variants)
    }

    fn call_lines(&self) -> Vec<String> {
        let managed_args: Vec<&str> = self
            .params
            .iter()
            .map(|p| p.managed_expr.as_str())
            .collect();
        let call = format!(
            "_diplomatInstance.{}({})",
            self.interface_name,
            managed_args.join(", ")
        );
        let ffi_err = format!(
            "return Raw.{}.FromErr({}.{});",
            self.raw_result_type, self.error_enum_type, self.ffi_error_variant
        );

        match &self.ok {
            None => vec![
                format!("{call};"),
                format!("return Raw.{}.FromOk();", self.raw_result_type),
            ],
            Some(ok) => {
                let managed = ok.managed_type();
                let raw_value = ok.to_raw_expr("_diplomatResult");
                let mut lines = vec![format!("{managed} _diplomatResult = {call};")];
                match ok {
                    CallbackValue::Primitive(_) => {}
                    CallbackValue::Enum { valid_variants, .. } => {
                        if valid_variants.is_empty() {
                            lines.push(ffi_err);
                            return lines;
                        }
                        let valid = enum_valid_expr("_diplomatResult", valid_variants);
                        lines.push(format!("if (!({valid})) {{ {ffi_err} }}"));
                    }
                    CallbackValue::Struct {
                        enum_field_checks, ..
                    } => {
                        for check in enum_field_checks {
                            let expr = format!("_diplomatResult.{}", check.field_name);
                            if check.valid_variants.is_empty() {
                                lines.push(ffi_err);
                                return lines;
                            }
                            let valid = enum_valid_expr(&expr, &check.valid_variants);
                            lines.push(format!("if (!({valid})) {{ {ffi_err} }}"));
                        }
                    }
                }
                lines.push(format!(
                    "return Raw.{}.FromOk({raw_value});",
                    self.raw_result_type
                ));
                lines
            }
        }
    }
}

impl<'ctx, 'tcx> ItemGenContext<'ctx, 'tcx> {
    fn lower_trait_ok_value(
        &self,
        ty: &hir::Type<hir::InputOnly>,
        trait_name: &str,
        method_name: &str,
    ) -> Option<(CallbackValue, DotnetReturnType)> {
        let context = format!("trait method `{trait_name}::{method_name}` return");
        match ty {
            hir::Type::Primitive(p) => {
                let primitive = self.lower_primitive(p)?;
                Some((
                    CallbackValue::Primitive(primitive),
                    DotnetReturnType::Primitive(primitive),
                ))
            }
            hir::Type::Enum(path) => {
                let (name, valid_variants) = self.enum_valid_variants(path, &context)?;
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
                let enum_field_checks =
                    self.validate_struct_for_callback(struct_def, &name, &context)?;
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
                    "[.NET backend] trait method `{trait_name}::{method_name}` returns an \
                     unsupported `Result` Ok type `{other:?}`; only `()`, supported primitives, \
                     enums, and non-zero-sized by-value structs are supported"
                ));
                None
            }
        }
    }

    fn lower_trait_method(
        &self,
        trait_name: &str,
        method: &'tcx hir::Callback,
        pending_results: &mut Vec<DotnetResult>,
    ) -> Option<(DotnetTraitMethod, Vec<String>)> {
        let rust_name = match &method.name {
            Some(ident) => ident.as_str().to_string(),
            None => {
                self.errors.push_error(format!(
                    "[.NET backend] trait `{trait_name}` has an unnamed method"
                ));
                return None;
            }
        };
        if method.param_self.is_none() {
            self.errors.push_error(format!(
                "[.NET backend] trait method `{trait_name}::{rust_name}` must take a `self` receiver"
            ));
            return None;
        }

        let (ok, ok_ret_ty, err_enum_path) = match &*method.output {
            hir::ReturnType::Fallible(ok_ty, Some(hir::Type::Enum(err_enum))) => {
                let (ok, ok_ret_ty) = match ok_ty {
                    hir::SuccessType::Unit => (None, DotnetReturnType::Unit),
                    hir::SuccessType::OutType(ty) => {
                        let (value, ret_ty) =
                            self.lower_trait_ok_value(ty, trait_name, &rust_name)?;
                        (Some(value), ret_ty)
                    }
                    other => {
                        self.errors.push_error(format!(
                            "[.NET backend] trait method `{trait_name}::{rust_name}` has \
                             unsupported `Result` success type `{other:?}`"
                        ));
                        return None;
                    }
                };
                (ok, ok_ret_ty, err_enum)
            }
            other => {
                self.errors.push_error(format!(
                    "[.NET backend] trait method `{trait_name}::{rust_name}` must return \
                     `Result<T, E>` where `E` is an enum with a `#[diplomat::attr(*, ffi_error)]` \
                     variant. Found: {other:?}"
                ));
                return None;
            }
        };

        let (_, error_enum_valid_variants) = self.enum_valid_variants(
            err_enum_path,
            &format!("trait method `{trait_name}::{rust_name}` error"),
        )?;
        let error_type = DotnetErrorType::enum_error(err_enum_path, self);
        let Some((error_enum_type, ffi_error_variant)) = error_type
            .ffi_error_variant()
            .map(|(e, v)| (e.to_string(), v.to_string()))
        else {
            self.errors.push_error(format!(
                "[.NET backend] trait method `{trait_name}::{rust_name}` error enum \
                 `{error_type}` must mark one variant with `#[diplomat::attr(*, ffi_error)]`"
            ));
            return None;
        };
        let exception_name = error_type.exception_name(self.exception_trim_suffix);
        let result_struct = DotnetResult::new(
            self.namespace.to_string(),
            ok_ret_ty,
            error_type,
            exception_name.clone(),
        );
        let raw_result_type = result_struct.result_struct_name.to_string();

        let mut interface_params = Vec::with_capacity(method.params.len());
        let mut signature_param_types = Vec::with_capacity(method.params.len());
        let mut seen_param_names = HashSet::with_capacity(method.params.len());
        let mut params = Vec::with_capacity(method.params.len());
        let mut uses_utf8_span = false;

        for (index, param) in method.params.iter().enumerate() {
            let raw_name = format!("_diplomatArg{index}");
            let iface_param_name = match &param.name {
                Some(n) => self.formatter.fmt_param_name(n.as_str()).into_owned(),
                None => format!("arg{index}"),
            };
            if !seen_param_names.insert(iface_param_name.clone()) {
                self.errors.push_error(format!(
                    "[.NET backend] trait method `{trait_name}::{rust_name}` has duplicate C# \
                     parameter name `{iface_param_name}`"
                ));
                return None;
            }
            let context = format!("trait method `{trait_name}::{rust_name}` parameter");
            let mut param_needs_unsafe = false;
            let mut owned_opaque = None;
            let (iface_ty, raw_decl, managed_expr) = match &param.ty {
                hir::Type::Primitive(p) => {
                    let primitive = self.lower_primitive(p)?;
                    let raw_decl = if primitive.is_bool() {
                        format!("[MarshalAs(UnmanagedType.U1)] bool {raw_name}")
                    } else {
                        format!("{primitive} {raw_name}")
                    };
                    (primitive.to_string(), raw_decl, raw_name)
                }
                hir::Type::Enum(path) => {
                    let (ty, _) = self.enum_valid_variants(path, &context)?;
                    let raw_decl = format!("{ty} {raw_name}");
                    (ty, raw_decl, raw_name)
                }
                hir::Type::Struct(path) => match path.resolve(self.tcx) {
                    ReturnableStructDef::Struct(def) => {
                        let ty = self.returnable_struct_name(path)?;
                        self.validate_struct_for_callback(def, &ty, &context)?;
                        let raw_decl = format!("Raw.{ty} {raw_name}");
                        let managed_expr = format!("{ty}.FromFFI({raw_name})");
                        (ty, raw_decl, managed_expr)
                    }
                    ReturnableStructDef::OutStruct(def) => {
                        self.errors.push_error(format!(
                            "[.NET backend] trait method `{trait_name}::{rust_name}` takes \
                             unsupported out-struct parameter `{}`",
                            def.name
                        ));
                        return None;
                    }
                    _ => {
                        self.errors.push_error(format!(
                            "[.NET backend] trait method `{trait_name}::{rust_name}` takes \
                             unsupported struct parameter"
                        ));
                        return None;
                    }
                },
                hir::Type::Slice(slice) => {
                    let (iface_ty, raw, managed_expr, param_uses_utf8_span) = self
                        .lower_borrowed_slice_callback_param(
                            slice,
                            &raw_name,
                            &format!("trait method `{trait_name}::{rust_name}`"),
                        )?;
                    uses_utf8_span |= param_uses_utf8_span;
                    param_needs_unsafe = true;
                    (iface_ty, format!("{raw} {raw_name}"), managed_expr)
                }
                hir::Type::Opaque(path) if path.is_owned() => {
                    let managed_var = format!("_diplomatManagedArg{index}");
                    let (iface_ty, raw_decl, owned) = self.lower_owned_opaque_callback_param(
                        path,
                        raw_name,
                        managed_var.clone(),
                        format!("_diplomatRawArg{index}"),
                        &format!("trait method `{trait_name}::{rust_name}`"),
                    )?;
                    owned_opaque = Some(owned);
                    param_needs_unsafe = true;
                    (iface_ty, raw_decl, managed_var)
                }
                other => {
                    self.errors.push_error(format!(
                        "[.NET backend] trait method `{trait_name}::{rust_name}` takes \
                         unsupported parameter type `{other:?}`; only primitives, enums, \
                         non-zero-sized by-value structs, borrowed strings, immutable \
                         `&[u8]`/`&[u16]`/`&[u32]` slices, and owned opaques (`Box<T>` / \
                         `Option<Box<T>>`) are supported"
                    ));
                    return None;
                }
            };

            // Nullable reference annotations (`T` vs `T?`) share one CLR overload signature (CS0111).
            signature_param_types.push(iface_ty.trim_end_matches('?').to_string());
            interface_params.push(format!("{iface_ty} {iface_param_name}"));
            params.push(DotnetTraitParam {
                raw_decl,
                managed_expr,
                needs_unsafe: param_needs_unsafe,
                owned_opaque,
            });
        }

        pending_results.push(result_struct);

        let interface_name = self.formatter.fmt_trait_method_name(method).into_owned();
        let interface_return_type = ok
            .as_ref()
            .map(CallbackValue::managed_type)
            .unwrap_or_else(|| "DiplomatVoid".to_string());

        Some((
            DotnetTraitMethod {
                rust_name,
                interface_name,
                interface_return_type,
                interface_params: interface_params.join(", "),
                uses_utf8_span,
                ok,
                raw_result_type,
                exception_name,
                error_enum_type,
                ffi_error_variant,
                error_enum_valid_variants,
                params,
            },
            signature_param_types,
        ))
    }

    fn lower_trait(
        &self,
        id: TraitId,
        trait_def: &'tcx TraitDef,
        used_public_names: &mut HashSet<String>,
    ) -> Option<RenderedTrait> {
        let stem = self.formatter.fmt_trait_ident(id).into_owned();
        let interface_name = self.formatter.fmt_trait_name(id).into_owned();

        let stem_lower = stem.to_ascii_lowercase();
        if is_reserved_runtime_stem(&stem)
            || RESERVED_GENERATED_PREFIXES
                .iter()
                .any(|prefix| stem_lower.starts_with(&prefix.to_ascii_lowercase()))
        {
            self.errors.push_error(format!(
                "[.NET backend] trait `{stem}` collides with a reserved .NET runtime helper name"
            ));
            return None;
        }
        if !used_public_names.insert(stem_lower) {
            self.errors.push_error(format!(
                "[.NET backend] trait `{stem}` collides with another generated .NET type name"
            ));
            return None;
        }
        if trait_def.lifetimes.num_lifetimes() > 0 {
            self.errors.push_error(format!(
                "[.NET backend] trait `{stem}` declares trait-level lifetimes, which are not \
                 supported"
            ));
            return None;
        }

        let mut methods = Vec::with_capacity(trait_def.methods.len());
        let mut pending_results = Vec::with_capacity(trait_def.methods.len());
        let mut seen_signatures: HashSet<(String, Vec<String>)> = HashSet::new();
        let mut all_ok = true;

        for method in &trait_def.methods {
            match self.lower_trait_method(&stem, method, &mut pending_results) {
                Some((lowered, sig_params)) => {
                    if lowered.interface_name.trim_start_matches('@') == stem {
                        self.errors.push_error(format!(
                            "[.NET backend] trait method `{stem}::{}` collides with its enclosing \
                             C# interface name `{stem}` (CS0542)",
                            lowered.rust_name
                        ));
                        all_ok = false;
                        continue;
                    }
                    let sig = (lowered.interface_name.clone(), sig_params);
                    if !seen_signatures.insert(sig) {
                        self.errors.push_error(format!(
                            "[.NET backend] trait `{stem}` has duplicate C# interface method \
                             signature `{}`",
                            lowered.interface_name
                        ));
                        all_ok = false;
                    } else {
                        methods.push(lowered);
                    }
                }
                None => {
                    all_ok = false;
                }
            }
        }

        // Whole-trait rejection: never emit a partial VTable with fewer slots than Rust.
        if !all_ok {
            return None;
        }

        {
            let mut registry = self.result_struct_registry.borrow_mut();
            for result in pending_results {
                registry.insert(result.key(), result);
            }
        }

        let uses_utf8_span = methods.iter().any(|m| m.uses_utf8_span);
        let uses_diplomat_void = methods.iter().any(|m| m.ok.is_none());
        let interface_content = TraitInterfaceTemplate {
            namespace: self.namespace,
            interface_name: &interface_name,
            uses_diplomat_namespace: uses_utf8_span || uses_diplomat_void,
            methods: &methods,
        }
        .render()
        .expect("Failed to render trait interface template");

        let raw_content = TraitRawTemplate {
            namespace: self.namespace,
            stem: &stem,
            methods: &methods,
        }
        .render()
        .expect("Failed to render trait raw template");

        let glue_content = TraitGlueTemplate {
            namespace: self.namespace,
            stem: &stem,
            interface_name: &interface_name,
            methods: &methods,
        }
        .render()
        .expect("Failed to render trait glue template");

        self.valid_traits.borrow_mut().insert(
            id,
            LoweredTraitRef {
                stem: stem.clone(),
                interface_name,
            },
        );

        Some(RenderedTrait {
            stem,
            uses_utf8_span,
            uses_diplomat_void,
            interface_content,
            raw_content,
            glue_content,
        })
    }

    pub(crate) fn render_all_traits(&self) -> Vec<RenderedTrait> {
        let mut used_public_names = HashSet::new();
        for (id, ty) in self.tcx.all_types() {
            if ty.attrs().disable {
                continue;
            }
            let display_name = self.formatter.fmt_type_name(id);
            let bare = display_name.trim_start_matches('@');
            let lower = bare.to_ascii_lowercase();
            if matches!(
                ty,
                hir::TypeDef::Opaque(_) | hir::TypeDef::Struct(_) | hir::TypeDef::OutStruct(_)
            ) {
                used_public_names.insert(format!("raw{lower}"));
            }
            let exc_stem = match self.exception_trim_suffix {
                Some(suffix) => bare.strip_suffix(suffix).unwrap_or(bare),
                None => bare,
            };
            used_public_names.insert(format!("{}exception", exc_stem.to_ascii_lowercase()));
            used_public_names.insert(lower);
        }

        let mut rendered = Vec::new();
        for (id, trait_def) in self.tcx.all_traits() {
            if trait_def.attrs.disable {
                continue;
            }
            let _guard = self.errors.set_context_ty((&trait_def.name).into());
            if let Some(tr) = self.lower_trait(id, trait_def, &mut used_public_names) {
                rendered.push(tr);
            }
        }
        rendered
    }

    pub(super) fn lookup_valid_trait(&self, id: TraitId) -> Option<LoweredTraitRef> {
        self.valid_traits.borrow().get(&id).cloned()
    }
}
