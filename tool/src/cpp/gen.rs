use super::header::Header;
use super::Cpp2Formatter;
use crate::c::Header as C2Header;
use crate::c::ItemGenContext as CItemGenContext;
use crate::config;
use crate::read_custom_binding;
use crate::ErrorStore;
use askama::Template;
use diplomat_core::hir::borrowing_param::ParamBorrowInfo;
use diplomat_core::hir::CallbackInstantiationFunctionality;
use diplomat_core::hir::IncludeLocation;
use diplomat_core::hir::IncludeSource;
use diplomat_core::hir::OpaqueId;
use diplomat_core::hir::OpaquePath;
use diplomat_core::hir::Slice;
use diplomat_core::hir::TraitId;
use diplomat_core::hir::TraitIdGetter;
use diplomat_core::hir::{
    self, MaybeOwn, Mutability, OpaqueOwner, ReturnType, SelfType, StructPathLike, SuccessType,
    SymbolId, TyPosition, Type, TypeDef,
};
use std::borrow::Cow;
use std::collections::HashMap;

use crate::c::CAPI_NAMESPACE;
use crate::filters;

/// A type name with a corresponding variable name, such as a struct field or a function parameter.
pub struct NamedType<'a> {
    pub(crate) var_name: Cow<'a, str>,
    pub(crate) type_name: Cow<'a, str>,
    /// Default value (for method params, but could eventually be for structs).
    pub(crate) default_value: Option<Cow<'a, str>>,
    pub(crate) lifetimebound: bool,
}

impl<'a> NamedType<'a> {
    fn type_name(&'a self) -> Cow<'a, str> {
        self.type_name.clone()
    }
}

/// We generate a pair of methods for writeables, one which returns a std::string
/// and one which operates on a WriteTrait
struct MethodWriteableInfo<'a> {
    /// The method name. Usually `{}_write()`, but could potentially
    /// be made customizeable
    method_name: Cow<'a, str>,
    /// The return type for the method without the std::string
    return_ty: Cow<'a, str>,
    c_to_cpp_return_expression: Option<Cow<'a, str>>,
}

/// Everything needed for rendering a method.
pub struct MethodInfo<'a> {
    /// HIR of the method being rendered
    method: &'a hir::Method,
    /// The C++ return type
    return_ty: Cow<'a, str>,
    /// The C++ method name
    method_name: Cow<'a, str>,
    /// The C method name
    abi_name: String,
    /// Qualifiers for the function that come before the declaration (like "static")
    pre_qualifiers: Vec<Cow<'a, str>>,
    /// Qualifiers for the function that come after the declaration (like "const")
    post_qualifiers: Vec<Cow<'a, str>>,
    /// Type declarations for the C++ parameters
    param_decls: Vec<NamedType<'a>>,
    /// Default arguments need complete types, which may not be available in the declaration.
    /// For methods like this, we define defaults in the definition instead.
    defaults_must_be_in_definition: bool,
    /// Parameter validations, such as string checks
    param_validations: Vec<String>,
    /// Conversion code from C++ to C, used to fill out cpp_to_c_params before a call. Used for converting clones of structs to references.
    param_pre_conversions: Vec<String>,
    /// C++ conversion code for each parameter of the C function
    cpp_to_c_params: Vec<Cow<'a, str>>,
    /// Conversion code of params from C to C++, grabbing the results of cpp_to_c_params and converting them into something C++ friendly. Used for converting references to clones of structs.
    param_post_conversions: Vec<String>,
    /// If the function has a return value, the C++ code for the conversion. Assumes that
    /// the C function return value is saved to a variable named `result` or that the
    /// DiplomatWrite, if present, is saved to a variable named `output`.
    c_to_cpp_return_expression: Option<Cow<'a, str>>,

    /// If the method returns a writeable, the info for that
    writeable_info: Option<MethodWriteableInfo<'a>>,
    docs: String,
    owned_slice_doc: Option<&'static str>,
    deprecated: Option<&'a str>,
    extra_impl_code: ExtraCode,
}

/// An expression with a corresponding variable name, such as a struct field or a function parameter.
struct NamedExpression<'a> {
    var_name: Cow<'a, str>,
    expression: Cow<'a, str>,
}

#[derive(Template)]
#[template(path = "cpp/free_functions.h.jinja", escape = "none")]
/// Header for the implementation of a block of functions.
pub(crate) struct FuncImplTemplate<'a> {
    pub namespace: Option<String>,
    pub methods: Vec<MethodInfo<'a>>,
    pub c_header: C2Header,
    pub fmt: &'a Cpp2Formatter<'a>,
}

pub(crate) struct ExtraCode {
    pub pre: String,
    pub post: String,
    pub inner: String,
}

/// Context for generating a particular type's header
pub(crate) struct ItemGenContext<'ccx, 'tcx, 'header> {
    pub formatter: &'ccx Cpp2Formatter<'tcx>,
    /// Use instead of CppConfig to allow access to SharedConfig.
    pub config: &'ccx config::Config,
    pub errors: &'ccx ErrorStore<'tcx, String>,
    pub c: CItemGenContext<'ccx, 'tcx, 'header>,
    pub impl_header: &'header mut Header<'ccx>,
    pub decl_header: &'header mut Header<'ccx>,
    /// For generating type names, do we need to include headers to grab additional ctypes info?
    /// (Used for struct fields and trait definitions)
    pub generate_definition_includes: bool,
}

impl<'ccx, 'tcx: 'ccx> ItemGenContext<'ccx, 'tcx, '_> {
    fn def_extra_code_from_attrs(
        &self,
        custom_extra_code: &HashMap<IncludeLocation, IncludeSource>,
    ) -> ExtraCode {
        let extra_def_code = if let Some(s) = custom_extra_code.get(&IncludeLocation::DefBlock) {
            read_custom_binding(s, self.config, self.errors).unwrap_or_default()
        } else {
            Default::default()
        };

        let pre_extra_def_code =
            if let Some(s) = custom_extra_code.get(&IncludeLocation::PreDefBlock) {
                read_custom_binding(s, self.config, self.errors).unwrap_or_default()
            } else {
                Default::default()
            };

        let post_extra_def_code =
            if let Some(s) = custom_extra_code.get(&IncludeLocation::PostDefBlock) {
                read_custom_binding(s, self.config, self.errors).unwrap_or_default()
            } else {
                Default::default()
            };
        ExtraCode {
            pre: pre_extra_def_code,
            post: post_extra_def_code,
            inner: extra_def_code,
        }
    }

    fn impl_extra_code_from_attrs(
        &self,
        custom_extra_code: &HashMap<IncludeLocation, IncludeSource>,
    ) -> ExtraCode {
        let extra_impl_code = if let Some(s) = custom_extra_code.get(&IncludeLocation::ImplBlock) {
            read_custom_binding(s, self.config, self.errors).unwrap_or_default()
        } else {
            Default::default()
        };

        let pre_extra_impl_code =
            if let Some(s) = custom_extra_code.get(&IncludeLocation::PreImplBlock) {
                read_custom_binding(s, self.config, self.errors).unwrap_or_default()
            } else {
                Default::default()
            };

        ExtraCode {
            pre: pre_extra_impl_code,
            post: Default::default(),
            inner: extra_impl_code,
        }
    }

    /// Adds an enum definition to the current decl and impl headers.
    ///
    /// The enum is defined in C++ using a `class` with a single private field that is the
    /// C enum type. This enables us to add methods to the enum and generally make the enum
    /// behave more like an upgraded C++ type. We don't use `enum class` because methods
    /// cannot be added to it.
    pub fn gen_enum_def(&mut self, id: hir::EnumId) {
        let ty = self.c.tcx.resolve_enum(id);
        let type_name = self.formatter.fmt_type_name(id.into());
        let type_name_unnamespaced = self.formatter.fmt_type_name_unnamespaced(id.into());
        let ctype = self.formatter.fmt_c_type_name(id.into());
        let c_header = self.c.gen_enum_def(id);
        let c_impl_header = self.c.gen_impl(id.into());

        let _guard = self.errors.set_context_ty((&ty.name).into());

        let methods = ty
            .methods
            .iter()
            .flat_map(|method| self.gen_method_info(id.into(), method))
            .collect::<Vec<_>>();

        let mut found_default: Option<&hir::EnumVariant> = None;
        let mut found_zero = None;

        // Not all enums have a zero-variant; zero-initializing those is a mistake and will
        // lead to aborts in the conversion code. To allow default-initialization, we generate *some*
        // default ctor. It is, in order: the explicit default variant, OR the variant with 0 discriminant,
        // OR the first variant.
        for v in ty.variants.iter() {
            if v.attrs.default {
                if let Some(existing) = found_default {
                    self.errors.push_error(format!(
                        "Found multiple default variants for enum: {} and {}",
                        existing.name, v.name
                    ))
                }
                found_default = Some(v)
            }
            if v.discriminant == 0 {
                found_zero = Some(v)
            }
        }

        let default_variant = found_default
            .or(found_zero)
            .unwrap_or(ty.variants.first().unwrap());

        let extra_def_code = self.def_extra_code_from_attrs(&ty.attrs.custom_extra_code);

        let default_variant = self.formatter.fmt_enum_variant(default_variant);
        #[derive(Template)]
        #[template(path = "cpp/enum_decl.h.jinja", escape = "none")]
        struct DeclTemplate<'a> {
            ty: &'a hir::EnumDef,
            fmt: &'a Cpp2Formatter<'a>,
            type_name: &'a str,
            ctype: &'a str,
            methods: &'a [MethodInfo<'a>],
            namespace: Option<&'a str>,
            type_name_unnamespaced: &'a str,
            c_header: C2Header,
            docs: &'a str,
            deprecated: Option<&'a str>,
            default_variant: Cow<'a, str>,
            extra_def_code: ExtraCode,
            is_sliceable: bool,
        }

        DeclTemplate {
            ty,
            fmt: self.formatter,
            type_name: &type_name,
            ctype: &ctype,
            methods: methods.as_slice(),
            namespace: ty.attrs.namespace.as_deref(),
            type_name_unnamespaced: &type_name_unnamespaced,
            c_header,
            docs: &self.formatter.fmt_docs(&ty.docs, &ty.attrs),
            deprecated: ty.attrs.deprecated.as_deref(),
            default_variant,
            extra_def_code,
            is_sliceable: ty.attrs.abi_compatible && ty.usage.sliced,
        }
        .render_into(self.decl_header)
        .unwrap();

        #[derive(Template)]
        #[template(path = "cpp/enum_impl.h.jinja", escape = "none")]
        struct ImplTemplate<'a> {
            ty: &'a hir::EnumDef,
            fmt: &'a Cpp2Formatter<'a>,
            type_name: &'a str,
            ctype: &'a str,
            methods: &'a [MethodInfo<'a>],
            namespace: Option<&'a str>,
            c_header: C2Header,
            extra_impl_code: ExtraCode,
        }

        ImplTemplate {
            ty,
            fmt: self.formatter,
            type_name: &type_name,
            ctype: &ctype,
            methods: methods.as_slice(),
            namespace: ty.attrs.namespace.as_deref(),
            c_header: c_impl_header,
            extra_impl_code: self.impl_extra_code_from_attrs(&ty.attrs.custom_extra_code),
        }
        .render_into(self.impl_header)
        .unwrap();
    }

    pub fn gen_opaque_def(&mut self, id: OpaqueId) {
        let type_name = self.formatter.fmt_type_name(id.into());
        let type_name_unnamespaced = self.formatter.fmt_type_name_unnamespaced(id.into());
        let ctype = self.formatter.fmt_c_type_name(id.into());
        let ty = self.c.tcx.resolve_opaque(id);
        let dtor_name = self
            .formatter
            .namespace_c_name(id.into(), ty.dtor_abi_name.as_str());

        let c_header = self.c.gen_opaque_def(id);
        let c_impl_header = self.c.gen_impl(id.into());

        let methods = ty
            .methods
            .iter()
            .flat_map(|method| self.gen_method_info(id.into(), method))
            .collect::<Vec<_>>();

        let extra_def_code = self.def_extra_code_from_attrs(&ty.attrs.custom_extra_code);

        #[derive(Template)]
        #[template(path = "cpp/opaque_decl.h.jinja", escape = "none")]
        struct DeclTemplate<'a> {
            // ty: &'a hir::OpaqueDef,
            fmt: &'a Cpp2Formatter<'a>,
            type_name: &'a str,
            ctype: &'a str,
            methods: &'a [MethodInfo<'a>],
            namespace: Option<&'a str>,
            type_name_unnamespaced: &'a str,
            c_header: C2Header,
            docs: &'a str,
            deprecated: Option<&'a str>,
            extra_def_code: ExtraCode,
        }

        DeclTemplate {
            // ty,
            fmt: self.formatter,
            type_name: &type_name,
            ctype: &ctype,
            methods: methods.as_slice(),
            namespace: ty.attrs.namespace.as_deref(),
            type_name_unnamespaced: &type_name_unnamespaced,
            c_header,
            docs: &self.formatter.fmt_docs(&ty.docs, &ty.attrs),
            deprecated: ty.attrs.deprecated.as_deref(),
            extra_def_code,
        }
        .render_into(self.decl_header)
        .unwrap();

        #[derive(Template)]
        #[template(path = "cpp/opaque_impl.h.jinja", escape = "none")]
        struct ImplTemplate<'a> {
            // ty: &'a hir::OpaqueDef,
            fmt: &'a Cpp2Formatter<'a>,
            type_name: &'a str,
            ctype: &'a str,
            dtor_name: String,
            methods: &'a [MethodInfo<'a>],
            namespace: Option<&'a str>,
            c_header: C2Header,
            extra_impl_code: ExtraCode,
        }

        ImplTemplate {
            // ty,
            fmt: self.formatter,
            type_name: &type_name,
            ctype: &ctype,
            dtor_name,
            methods: methods.as_slice(),
            namespace: ty.attrs.namespace.as_deref(),
            c_header: c_impl_header,
            extra_impl_code: self.impl_extra_code_from_attrs(&ty.attrs.custom_extra_code),
        }
        .render_into(self.impl_header)
        .unwrap();
    }

    pub fn gen_struct_def<P: TyPosition + 'ccx>(&mut self, id: P::StructId) {
        let def = P::resolve_struct(self.c.tcx, id);
        let type_name = self.formatter.fmt_type_name(id.into());
        let type_name_unnamespaced = self.formatter.fmt_type_name_unnamespaced(id.into());
        let ctype = self.formatter.fmt_c_type_name(id.into());

        let namespace = def.attrs.namespace.clone();

        let c_header = self.c.gen_struct_def::<P>(id);
        let c_impl_header = self.c.gen_impl(id.into());

        let is_in_mut_struct =
            def.attrs.mut_struct_ref || self.config.cpp_config.structs_always_mut_ref;

        self.generate_definition_includes = true;
        let field_decls = def
            .fields
            .iter()
            .map(|field| self.gen_field_ty_decl(is_in_mut_struct, &field.ty, field.name.as_str()))
            .collect::<Vec<_>>();
        self.generate_definition_includes = false;

        let cpp_to_c_fields = def
            .fields
            .iter()
            .enumerate()
            .map(|(idx, field)| {
                self.gen_cpp_to_c_for_field(
                    is_in_mut_struct,
                    if def.attrs.tuple { Some(idx) } else { None },
                    field,
                    namespace.clone(),
                )
            })
            .collect::<Vec<_>>();

        let c_to_cpp_fields = def
            .fields
            .iter()
            .map(|field| self.gen_c_to_cpp_for_field("c_struct.", is_in_mut_struct, field))
            .collect::<Vec<_>>();

        let methods = def
            .methods
            .iter()
            .flat_map(|method| self.gen_method_info(SymbolId::TypeId(id.into()), method))
            .collect::<Vec<_>>();

        let extra_def_code = self.def_extra_code_from_attrs(&def.attrs.custom_extra_code);

        #[derive(Template)]
        #[template(path = "cpp/struct_decl.h.jinja", escape = "none")]
        struct DeclTemplate<'a> {
            // ty: &'a hir::OpaqueDef,
            fmt: &'a Cpp2Formatter<'a>,
            type_name: &'a str,
            ctype: &'a str,
            fields: &'a [NamedType<'a>],
            methods: &'a [MethodInfo<'a>],
            namespace: Option<&'a str>,
            type_name_unnamespaced: &'a str,
            c_header: C2Header,
            is_sliceable: bool,
            docs: &'a str,
            deprecated: Option<&'a str>,
            extra_def_code: ExtraCode,
            tuple: bool,
        }

        DeclTemplate {
            // ty,
            fmt: self.formatter,
            type_name: &type_name,
            ctype: &ctype,
            fields: field_decls.as_slice(),
            methods: methods.as_slice(),
            namespace: namespace.as_deref(),
            type_name_unnamespaced: &type_name_unnamespaced,
            c_header,
            is_sliceable: def.attrs.abi_compatible && def.usage.sliced,
            docs: &self.formatter.fmt_docs(&def.docs, &def.attrs),
            deprecated: def.attrs.deprecated.as_deref(),
            extra_def_code,
            tuple: def.attrs.tuple,
        }
        .render_into(self.decl_header)
        .unwrap();

        #[derive(Template)]
        #[template(path = "cpp/struct_impl.h.jinja", escape = "none")]
        struct ImplTemplate<'a> {
            // ty: &'a hir::OpaqueDef,
            fmt: &'a Cpp2Formatter<'a>,
            type_name: &'a str,
            ctype: &'a str,
            fields: &'a [NamedType<'a>],
            cpp_to_c_fields: &'a [NamedExpression<'a>],
            c_to_cpp_fields: &'a [NamedExpression<'a>],
            methods: &'a [MethodInfo<'a>],
            namespace: Option<&'a str>,
            c_header: C2Header,
            extra_impl_code: ExtraCode,
            tuple: bool,
        }

        ImplTemplate {
            // ty,
            fmt: self.formatter,
            type_name: &type_name,
            ctype: &ctype,
            fields: field_decls.as_slice(),
            cpp_to_c_fields: cpp_to_c_fields.as_slice(),
            c_to_cpp_fields: c_to_cpp_fields.as_slice(),
            methods: methods.as_slice(),
            namespace: def.attrs.namespace.as_deref(),
            c_header: c_impl_header,
            extra_impl_code: self.impl_extra_code_from_attrs(&def.attrs.custom_extra_code),
            tuple: def.attrs.tuple,
        }
        .render_into(self.impl_header)
        .unwrap();
    }

    pub fn gen_trait_def(&mut self, id: TraitId) {
        let trait_name = self.formatter.fmt_symbol_name(id.into());
        let trait_name_unnamespaced = self.formatter.fmt_trait_name_unnamespaced(id);
        let trait_def = self.c.tcx.resolve_trait(id);

        struct TraitMethodInfo<'a> {
            name: Cow<'a, str>,
            return_type_name: Cow<'a, str>,
            return_type: &'a ReturnType<hir::InputOnly>,
            return_method_call: Option<String>,
            params: Vec<NamedType<'a>>,
            deprecated: Option<&'a str>,
            c_ty: &'a crate::c::gen::CallbackInfo<'a>,
        }

        let (trait_info, c_header) = self.c.gen_trait_def(id);
        self.generate_definition_includes = true;
        let methods = trait_def
            .methods
            .iter()
            .enumerate()
            .map(|(idx, m)| {
                let ret = self.gen_cpp_return_type_name(&m.output, false);
                let return_method_call = match m.output.as_ref() {
                    ReturnType::Infallible(i) if i.is_unit() => None,
                    ReturnType::Infallible(..) => Some("replace_ret".to_string()),
                    ReturnType::Fallible(ok, err) => {
                        let ok_type_name = match ok {
                            hir::SuccessType::Unit => "std::monostate".into(),
                            hir::SuccessType::OutType(o) => self.gen_type_name(o),
                            _ => unreachable!("unknown AST/HIR variant"),
                        };
                        let err_type_name = match err {
                            Some(o) => self.gen_type_name(o),
                            None => "std::monostate".into(),
                        };
                        Some(format!(
                            "replace_result<{ok_type_name}, {err_type_name}, {}{}capi::{}>",
                            self.formatter.lib_name_ns_prefix,
                            if let Some(ns) = &trait_def.attrs.namespace {
                                format!("{ns}::")
                            } else {
                                "".into()
                            },
                            trait_info.methods[idx].return_ty
                        ))
                    }
                    ReturnType::Nullable(ref success) => {
                        let type_name = match success {
                            hir::SuccessType::Unit => "std::monostate".into(),
                            hir::SuccessType::OutType(o) => self.gen_type_name(o),
                            _ => unreachable!("unknown AST/HIR variant"),
                        };
                        Some(format!(
                            "replace_optional_ret<{}{}capi::{}, {type_name}>",
                            self.formatter.lib_name_ns_prefix,
                            if let Some(ns) = &trait_def.attrs.namespace {
                                format!("{ns}::")
                            } else {
                                "".into()
                            },
                            trait_info.methods[idx].return_ty
                        ))
                    }
                };
                let params = m
                    .params
                    .iter()
                    .map(|p| {
                        NamedType {
                            var_name: p
                                .name
                                .as_ref()
                                .expect("Found unnamed parameter in trait")
                                .as_str()
                                .into(),
                            type_name: self.gen_type_name(&p.ty),
                            default_value: None,
                            // TODO:
                            lifetimebound: false,
                        }
                    })
                    .collect::<Vec<_>>();

                TraitMethodInfo {
                    name: m
                        .name
                        .as_ref()
                        .expect("Could not get trait method name")
                        .as_str()
                        .into(),
                    return_type_name: ret,
                    return_type: &m.output,
                    return_method_call,
                    params,
                    deprecated: m.attrs.as_ref().and_then(|a| a.deprecated.as_deref()),
                    // Methods are in the same order, so this should be correrct:
                    c_ty: &trait_info.methods[idx],
                }
            })
            .collect::<Vec<_>>();

        let ctype = self.formatter.fmt_c_trait_name(id);

        #[derive(Template)]
        #[template(path = "cpp/trait_decl.h.jinja", escape = "none")]
        struct DeclTemplate<'a> {
            fmt: &'a Cpp2Formatter<'a>,
            ctype: Cow<'a, str>,
            c_header: C2Header,
            trait_name: &'a str,
            trait_name_unnamespaced: &'a str,
            namespace: Option<&'a str>,
            methods: &'a [TraitMethodInfo<'a>],
            docs: &'a str,
            deprecated: Option<&'a str>,
        }

        DeclTemplate {
            fmt: self.formatter,
            c_header,
            ctype: ctype.clone(),
            trait_name: &trait_name,
            trait_name_unnamespaced: &trait_name_unnamespaced,
            namespace: trait_def.attrs.namespace.as_deref(),
            methods: methods.as_slice(),
            docs: &self.formatter.fmt_docs(&trait_def.docs, &trait_def.attrs),
            deprecated: trait_def.attrs.deprecated.as_deref(),
        }
        .render_into(self.decl_header)
        .unwrap();

        #[derive(Template)]
        #[template(path = "cpp/trait_impl.h.jinja", escape = "none")]
        struct ImplTemplate<'a> {
            fmt: &'a Cpp2Formatter<'a>,
            trait_name: &'a str,
            trait_name_unnamespaced: &'a str,
            namespace: Option<&'a str>,
            ctype: Cow<'a, str>,
            methods: &'a [TraitMethodInfo<'a>],
        }

        ImplTemplate {
            fmt: self.formatter,
            trait_name: &trait_name,
            trait_name_unnamespaced: &trait_name_unnamespaced,
            namespace: trait_def.attrs.namespace.as_deref(),
            ctype,
            methods: methods.as_slice(),
        }
        .render_into(self.impl_header)
        .unwrap();
    }

    pub fn gen_method_info(
        &mut self,
        id: SymbolId,
        method: &'ccx hir::Method,
    ) -> Option<MethodInfo<'ccx>> {
        if method.attrs.disable {
            return None;
        }
        let lib_name_ns_prefix = &self.formatter.lib_name_ns_prefix;
        let _guard = self
            .errors
            .set_context_method(Cow::Owned(method.name.clone()));
        let method_name = self.formatter.fmt_method_name(method);
        let abi_name = self
            .formatter
            .namespace_c_name(id, method.abi_name.as_str());

        let mut this_borrowed = false;
        let mut visitor = method.borrowing_param_visitor(self.c.tcx, false);

        if let Some(param_self) = method.param_self.as_ref() {
            let info = visitor.visit_param(&param_self.ty.clone().into(), "this");
            if !matches!(
                info,
                ParamBorrowInfo::NotBorrowed | ParamBorrowInfo::TemporarySlice
            ) {
                this_borrowed = true;
            }
        }

        let mut param_decls = Vec::new();
        let mut cpp_to_c_params = Vec::new();

        let mut param_pre_conversions = Vec::new();
        let mut param_post_conversions = Vec::new();

        if let Some(param_self) = method.param_self.as_ref() {
            // Convert the self parameter as normal:
            let conversion = self.gen_cpp_to_c_self(&param_self.ty);
            // If we happen to be a reference to a struct (and we can't just do a reinterpret_cast on the pointer),
            // Then we need to add some pre- and post- function call conversions to:
            // 1. Create `thisDiplomatRefClone` as the converted FFI friendly struct.
            // 2. Pass in the reference to `thisDiplomatRefClone`
            // 3. Assign `*this` to the value of `thisDiplomatRefClone`
            let conversion = if let hir::ParamSelf {
                ty: SelfType::Struct(ref s),
                ..
            } = param_self
            {
                let attrs = &s.resolve(self.c.tcx).attrs;
                if !s.owner.is_owned() && !attrs.abi_compatible {
                    param_pre_conversions
                        .push(format!("auto thisDiplomatRefClone = {conversion};"));

                    if s.owner.mutability().is_mutable() {
                        param_post_conversions.push(format!(
                            "*this = {}::FromFFI(thisDiplomatRefClone);",
                            self.formatter.fmt_symbol_name(s.id().into())
                        ));
                    }
                    "&thisDiplomatRefClone".to_string().into()
                } else {
                    conversion
                }
            } else {
                conversion
            };

            cpp_to_c_params.push(conversion);
        }

        let mut param_validations = Vec::new();
        let mut owned_slice_doc = None;
        let mut returns_utf8_err = false;
        let mut defaults_must_be_in_definition = false;

        let namespace = match id {
            SymbolId::FunctionId(f) => self.c.tcx.resolve_function(f).attrs.namespace.clone(),
            SymbolId::TypeId(ty) => self.c.tcx.resolve_type(ty).attrs().namespace.clone(),
            _ => panic!("Unsupported SymbolId: {id:?}"),
        };

        for param in method.params.iter() {
            let mut decls = self.gen_ty_decl(&param.ty, param.name.as_str());
            let info = visitor.visit_param(&param.ty, decls.var_name.as_ref());
            if !matches!(
                info,
                ParamBorrowInfo::NotBorrowed | ParamBorrowInfo::TemporarySlice
            ) {
                decls.lifetimebound = true;
            }
            if let Some(d) = &param.attrs.default_value {
                let s = match d {
                    hir::DefaultArgValue::Bool(b) => b.to_string(),
                    hir::DefaultArgValue::Char(c) => format!(r#"{{ "{}", {} }}"#, c, c.len_utf8()),
                    hir::DefaultArgValue::Integer(i) => i.to_string(),
                    hir::DefaultArgValue::Float(f) => f.to_string(),
                    hir::DefaultArgValue::OptionNone => {
                        if matches!(&param.ty, Type::Opaque(_)) {
                            "nullptr".to_owned()
                        } else {
                            // A default constructs std::optional<T>, so T must be complete.
                            // Enums and structs may only be forward-declared in this header.
                            defaults_must_be_in_definition |=
                                matches!(param.ty.unwrap_option(), Type::Enum(_) | Type::Struct(_));
                            "std::nullopt".to_owned()
                        }
                    }
                    _ => panic!("Default arg value {d:?} not implemented."),
                };
                decls.default_value = Some(s.into());
            }
            let param_name = decls.var_name.clone();
            param_decls.push(decls);
            if matches!(
                param.ty.unwrap_option(),
                Type::Slice(Slice::Str(None, _) | Slice::Primitive(MaybeOwn::Own, _))
            ) {
                owned_slice_doc = Some("This uses the Diplomat 'owned slice' API under the hood, passing ownership to Rust, but will still copy the slice first into a Rust heap type.");
            }
            let utf8_str = match &param.ty {
                Type::Slice(Slice::Str(Some(_), hir::StringEncoding::Utf8)) => {
                    Some((String::new(), param_name.to_string()))
                }
                Type::Slice(Slice::Str(None, hir::StringEncoding::Utf8)) => {
                    Some((format!("!{param_name}.empty() && "), param_name.to_string()))
                }
                Type::DiplomatOption(inner)
                    if matches!(
                        **inner,
                        Type::Slice(Slice::Str(None, hir::StringEncoding::Utf8))
                    ) =>
                {
                    Some((
                        format!("{param_name}.has_value() && !{param_name}.value().empty() && "),
                        format!("{param_name}.value()"),
                    ))
                }
                _ => None,
            };
            if let Some((condition, str)) = utf8_str {
                param_validations.push(format!(
                    "if ({condition}!{lib_name_ns_prefix}diplomat::capi::diplomat_is_utf8_str({str}.data(), {str}.size())) {{\n  return {lib_name_ns_prefix}diplomat::Err<{lib_name_ns_prefix}diplomat::Utf8Error>();\n}}",
                ));
                returns_utf8_err = true;
            }

            let conversion = self.gen_cpp_to_c_for_type(
                &param.ty,
                param_name,
                Some(method.abi_name.to_string()),
                namespace.clone(),
            );
            // If we happen to be a reference to a struct (and we can't just do a reinterpret_cast on the pointer),
            // Then we need to add some pre- and post- function call conversions to:
            // 1. Create `varNameDiplomatRefClone` as the converted FFI friendly struct.
            // 2. Pass in the reference to `varNameDiplomatRefClone`
            // 3. Assign `varName` to the value of `varNameDiplomatRefClone`
            let conversion = if let hir::Param {
                ty: hir::Type::Struct(ref s),
                ..
            } = param
            {
                let attrs = &s.resolve(self.c.tcx).attrs;
                if !s.owner.is_owned() && !attrs.abi_compatible {
                    param_pre_conversions.push(format!(
                        "auto {}DiplomatRefClone = {};",
                        param.name, conversion
                    ));

                    if s.owner.mutability().is_mutable() {
                        param_post_conversions.push(format!(
                            "{} = {}::FromFFI({}DiplomatRefClone);",
                            param.name,
                            self.formatter.fmt_type_name(s.id()),
                            param.name
                        ));
                    }
                    format!("&{}DiplomatRefClone", param.name).into()
                } else {
                    conversion
                }
            } else {
                conversion
            };

            cpp_to_c_params.push(conversion);
        }

        /// The UTF8 errors are added in by the C++ backend when converting from C++
        /// types. We wrap them in another layer of diplomat::result.
        fn wrap_return_ty_and_expr_for_utf8(
            return_ty: &mut Cow<str>,
            c_to_cpp_return_expression: &mut Option<Cow<str>>,
            fmt: &Cpp2Formatter,
        ) {
            let lib_name_ns_prefix = &fmt.lib_name_ns_prefix;
            if let Some(return_expr) = c_to_cpp_return_expression {
                *c_to_cpp_return_expression = Some(
                    format!("{lib_name_ns_prefix}diplomat::Ok<{return_ty}>({return_expr})").into(),
                );
                *return_ty = format!(
                        "{lib_name_ns_prefix}diplomat::result<{return_ty}, {lib_name_ns_prefix}diplomat::Utf8Error>"
                    )
                    .into();
            } else {
                *c_to_cpp_return_expression =
                    Some(format!("{lib_name_ns_prefix}diplomat::Ok<std::monostate>()").into());
                *return_ty = format!(
                    "{lib_name_ns_prefix}diplomat::result<std::monostate, {lib_name_ns_prefix}diplomat::Utf8Error>"
                )
                .into();
            }
        }

        let mut return_ty = self.gen_cpp_return_type_name(&method.output, false);

        let mut c_to_cpp_return_expression =
            self.gen_c_to_cpp_for_return_type(&method.output, "result".into(), false);

        if returns_utf8_err {
            wrap_return_ty_and_expr_for_utf8(
                &mut return_ty,
                &mut c_to_cpp_return_expression,
                self.formatter,
            )
        };

        // If the return expression is a std::move, unwrap that, because the linter doesn't like it
        c_to_cpp_return_expression = c_to_cpp_return_expression.map(|expr| {
            if expr.starts_with("std::move") {
                expr["std::move(".len()..(expr.len() - 1)].to_owned().into()
            } else {
                expr
            }
        });

        // Writeable methods generate a `std::string foo()` and a
        // `template<typename W> void foo_write(W& writeable)` where `W` is a `WriteTrait`
        // implementor. The generic method needs its own return type and conversion code.
        let mut writeable_info = None;
        if method.output.is_write() {
            cpp_to_c_params.push("&write".into());
            let mut return_ty = self.gen_cpp_return_type_name(&method.output, true);

            let mut c_to_cpp_return_expression =
                self.gen_c_to_cpp_for_return_type(&method.output, "result".into(), true);
            if returns_utf8_err {
                wrap_return_ty_and_expr_for_utf8(
                    &mut return_ty,
                    &mut c_to_cpp_return_expression,
                    self.formatter,
                )
            };
            writeable_info = Some(MethodWriteableInfo {
                method_name: format!("{method_name}_write").into(),
                return_ty,
                c_to_cpp_return_expression,
            });
        }

        let pre_qualifiers =
            if method.param_self.is_none() && !matches!(id, SymbolId::FunctionId(..)) {
                vec!["static".into()]
            } else {
                vec![]
            };

        let mut post_qualifiers = match &method.param_self {
            Some(param_self)
                if param_self.ty.is_immutably_borrowed() || param_self.ty.is_consuming() =>
            {
                vec!["const".into()]
            }
            Some(_) => vec![],
            None => vec![],
        };

        if this_borrowed {
            post_qualifiers.push("DIPLOMAT_LIFETIME_BOUND".into());
        }

        Some(MethodInfo::<'ccx> {
            method,
            return_ty,
            method_name,
            abi_name,
            pre_qualifiers,
            post_qualifiers,
            param_decls,
            defaults_must_be_in_definition,
            param_pre_conversions,
            param_validations,
            param_post_conversions,
            cpp_to_c_params,
            c_to_cpp_return_expression,
            writeable_info,
            docs: self.formatter.fmt_docs(&method.docs, &method.attrs),
            owned_slice_doc,
            deprecated: method.attrs.deprecated.as_deref(),
            extra_impl_code: self.impl_extra_code_from_attrs(&method.attrs.custom_extra_code),
        })
    }

    /// Generates a field's type (based on [`Self::gen_ty_decl`]), with some carve outs based on the field's type.
    ///
    /// For some structs (i.e., mutable structs), not all types are not copy-constructible (i.e., references) across the boundary.
    /// So this converts those references to pointers.
    ///
    /// `is_in_mutable_struct` notes if the struct definition can be mutated by methods (some field types are altered if this is true).
    pub(crate) fn gen_field_ty_decl<'a, P: TyPosition>(
        &mut self,
        is_in_mutable_struct: bool,
        ty: &Type<P>,
        var_name: &'a str,
    ) -> NamedType<'a>
    where
        'ccx: 'a,
    {
        let mut res = self.gen_ty_decl(ty, var_name);
        match ty {
            Type::Opaque(op) if is_in_mutable_struct && !op.is_owned() => {
                res.type_name = self.gen_opaque_name::<P>(op, true);
            }
            _ => {}
        }
        res
    }

    /// Generates C++ code for referencing a particular type with a given name.
    pub(super) fn gen_ty_decl<'a, P: TyPosition>(
        &mut self,
        ty: &Type<P>,
        var_name: &'a str,
    ) -> NamedType<'a>
    where
        'ccx: 'a,
    {
        let var_name = self.formatter.fmt_param_name(var_name);
        let type_name = self.gen_type_name(ty);

        NamedType {
            var_name,
            type_name,
            default_value: None,
            lifetimebound: false,
        }
    }

    /// Generates C++ code for referencing a particular type.
    ///
    /// This function adds the necessary type imports to the decl and impl files.
    pub(crate) fn gen_type_name<P: TyPosition>(&mut self, ty: &Type<P>) -> Cow<'ccx, str> {
        let lib_name_ns_prefix = &self.formatter.lib_name_ns_prefix;
        match *ty {
            Type::Primitive(prim) => self.formatter.fmt_primitive_as_c(prim),
            Type::Opaque(ref op) => self.gen_opaque_name::<P>(op, false),
            Type::Struct(ref st) => self.gen_struct_name::<P>(st),
            Type::Enum(ref e) => self.gen_enum_name(e),
            Type::Slice(hir::Slice::Str(_, encoding)) => self.formatter.fmt_borrowed_str(encoding),
            Type::Slice(hir::Slice::Primitive(b, p)) => {
                let ret = self.formatter.fmt_primitive_as_c(p);
                // Owned slices get copied, so they can be passed in as const.
                let mutability = if b.is_owned() {
                    Mutability::Immutable
                } else {
                    b.mutability()
                };
                let ret = self.formatter.fmt_borrowed_slice(&ret, mutability);
                ret.into_owned().into()
            }
            Type::Slice(hir::Slice::Strs(encoding)) => format!(
                "{lib_name_ns_prefix}diplomat::span<const {}>",
                self.formatter.fmt_borrowed_str_in_slice(encoding)
            )
            .into(),
            Type::Slice(hir::Slice::Struct(b, ref st_ty)) => {
                let st_name = self.gen_struct_name::<P>(st_ty);
                let ret = self.formatter.fmt_borrowed_slice(&st_name, b.mutability());
                ret.into_owned().into()
            }
            Type::Slice(hir::Slice::Enum(b, ref enm_ty)) => {
                let enm_name = self.gen_enum_name(enm_ty);
                let ret = self.formatter.fmt_borrowed_slice(&enm_name, b.mutability());
                ret.into_owned().into()
            }
            Type::Slice(hir::Slice::Opaque(b, ref op_ty)) => {
                // Treat the inner type as mutable, we'll handle adding `const` directives in a second:
                let type_name = self.gen_opaque_name::<hir::Everywhere>(op_ty, true);
                let ret = self
                    .formatter
                    .fmt_borrowed_slice(&type_name, b.mutability());
                ret.into_owned().into()
            }
            Type::Callback(ref cb) => format!("std::function<{}>", self.gen_fn_sig(cb)).into(),
            Type::DiplomatOption(ref inner) => {
                format!("std::optional<{}>", self.gen_type_name(inner)).into()
            }
            Type::ImplTrait(ref tr) => {
                let id = tr.id();
                self.impl_header
                    .includes
                    .insert(self.formatter.fmt_impl_header_path(id.into()));
                self.decl_header
                    .includes
                    .insert(self.formatter.fmt_decl_header_path(id.into()));
                // We require a pointer for polymorphism, and it's unique because we expect to own the value.
                format!(
                    "std::unique_ptr<{}>",
                    self.formatter.fmt_symbol_name(id.into())
                )
                .into()
            }
            _ => unreachable!("unknown AST/HIR variant"),
        }
    }

    fn gen_enum_name(&mut self, e: &hir::EnumPath) -> Cow<'ccx, str> {
        let id = e.tcx_id.into();
        let type_name = self.formatter.fmt_type_name(id);
        let type_name_unnamespaced = self.formatter.fmt_type_name_unnamespaced(id);
        let def = self.c.tcx.resolve_type(id);
        if def.attrs().disable {
            self.errors
                .push_error(format!("Found usage of disabled type {type_name}"))
        }

        self.decl_header
            .append_forward(def, &type_name_unnamespaced);
        if self.generate_definition_includes {
            self.decl_header
                .includes
                .insert(self.formatter.fmt_decl_header_path(id.into()));
        }
        self.impl_header
            .includes
            .insert(self.formatter.fmt_impl_header_path(id.into()));
        type_name
    }

    fn gen_struct_name<P: TyPosition>(&mut self, st: &P::StructPath) -> Cow<'ccx, str> {
        let id = st.id();
        let type_name = self.formatter.fmt_type_name(id);

        let type_name_unnamespaced = self.formatter.fmt_type_name_unnamespaced(id);
        let def = self.c.tcx.resolve_type(id);
        if def.attrs().disable {
            self.errors
                .push_error(format!("Found usage of disabled type {type_name}"))
        }

        self.decl_header
            .append_forward(def, &type_name_unnamespaced);
        if self.generate_definition_includes {
            self.decl_header
                .includes
                .insert(self.formatter.fmt_decl_header_path(id.into()));
        }
        self.impl_header
            .includes
            .insert(self.formatter.fmt_impl_header_path(id.into()));

        let struct_ty = self.c.tcx.resolve_type(st.id());
        let is_in_mut_struct =
            def.attrs().mut_struct_ref || self.config.cpp_config.structs_always_mut_ref;
        if struct_ty.attrs().tuple && matches!(st.owner(), MaybeOwn::Own) {
            let field_names = match struct_ty {
                TypeDef::Struct(st) => st
                    .fields
                    .iter()
                    .map(|f| match &f.ty {
                        Type::Opaque(op) if is_in_mut_struct && !op.is_owned() => {
                            self.gen_opaque_name::<hir::Everywhere>(op, true)
                        }
                        _ => self.gen_type_name(&f.ty),
                    })
                    .collect::<Vec<_>>(),
                TypeDef::OutStruct(st) => st
                    .fields
                    .iter()
                    .map(|f| match &f.ty {
                        Type::Opaque(op) if is_in_mut_struct && !op.is_owned() => {
                            self.gen_opaque_name::<hir::OutputOnly>(op, true)
                        }
                        _ => self.gen_type_name(&f.ty),
                    })
                    .collect::<Vec<_>>(),
                _ => unreachable!(),
            };
            return self.formatter.fmt_tuple(field_names);
        }
        if let MaybeOwn::Borrow(borrow) = st.owner() {
            let mutability = borrow.mutability;
            match (borrow.is_owned(), false) {
                // unique_ptr is nullable
                (true, op) => self.formatter.fmt_owned(&type_name, op),
                (false, true) => self.formatter.fmt_optional_borrowed(&type_name, mutability),
                (false, false) => self.formatter.fmt_borrowed(&type_name, mutability),
            }
            .into_owned()
            .into()
        } else {
            type_name
        }
    }

    fn gen_opaque_name<P: TyPosition>(
        &mut self,
        op: &OpaquePath<hir::Optional, P::OpaqueOwnership>,
        use_mt_ptr: bool,
    ) -> Cow<'ccx, str> {
        let op_id = op.tcx_id.into();
        let type_name = self.formatter.fmt_type_name(op_id);
        let type_name_unnamespaced = self.formatter.fmt_type_name_unnamespaced(op_id);
        let def = self.c.tcx.resolve_type(op_id);

        if def.attrs().disable {
            self.errors
                .push_error(format!("Found usage of disabled type {type_name}"))
        }
        let mutability = op.owner.mutability().unwrap_or(hir::Mutability::Mutable);
        let ret = match (op.owner.is_owned(), op.is_optional()) {
            // unique_ptr is nullable
            (true, op) => self.formatter.fmt_owned(&type_name, op),
            (false, true) if !use_mt_ptr => {
                self.formatter.fmt_optional_borrowed(&type_name, mutability)
            }
            (false, false) if !use_mt_ptr => self.formatter.fmt_borrowed(&type_name, mutability),
            _ => self.c.formatter.fmt_ptr(&type_name, Mutability::Mutable),
        };

        let ret = ret.into_owned().into();

        // We don't append a header for this, since we already have a forward.
        // Note that we also need a forward for the C type in case of structs. The forward handling manages this.
        self.decl_header
            .append_forward(def, &type_name_unnamespaced);
        self.impl_header
            .includes
            .insert(self.formatter.fmt_impl_header_path(op_id.into()));
        ret
    }

    pub(crate) fn gen_fn_sig(&mut self, cb: &dyn CallbackInstantiationFunctionality) -> String {
        let t = cb.get_output_type().unwrap();

        let return_type = self.gen_cpp_return_type_name(t, false);

        let params_types = cb
            .get_inputs()
            .unwrap()
            .iter()
            .map(|p| self.gen_type_name(&p.ty).to_string())
            .collect::<Vec<_>>()
            .join(", ");

        format!("{return_type}({params_types})")
    }

    /// Generates a C++ expression that converts from the C++ self type to the corresponding C self type.
    pub(super) fn gen_cpp_to_c_self(&self, ty: &SelfType) -> Cow<'static, str> {
        match *ty {
            SelfType::Opaque(..) => "this->AsFFI()".into(),
            SelfType::Struct(ref s) => {
                let attrs = &s.resolve(self.c.tcx).attrs;
                if attrs.abi_compatible {
                    if let MaybeOwn::Borrow(b) = s.owner {
                        let c_name = self.formatter.namespace_c_name(
                            s.id().into(),
                            &self.formatter.fmt_type_name_unnamespaced(s.id()),
                        );

                        return match b.mutability {
                            Mutability::Immutable => {
                                format!("reinterpret_cast<const {c_name}*>(this)")
                            }
                            Mutability::Mutable => {
                                format!("reinterpret_cast<{c_name}*>(this)")
                            }
                        }
                        .into();
                    }
                }
                "this->AsFFI()".into()
            }
            SelfType::Enum(..) => "this->AsFFI()".into(),
            _ => unreachable!("unknown AST/HIR variant"),
        }
    }

    /// Generates one or two C++ expressions that convert from a C++ field to the corresponding C field.
    ///
    /// Returns `NamedExpression`s whose `var_name` corresponds to the field of the C struct.
    ///
    /// `cpp_struct_access` should be code for referencing a field of the C++ struct.
    /// `is_in_mutable_struct` notes if the struct definition can be mutated by methods (some field types are altered if this is true).
    fn gen_cpp_to_c_for_field<'a, P: TyPosition>(
        &mut self,
        is_in_mutable_struct: bool,
        tuple_idx: Option<usize>,
        field: &'a hir::StructField<P>,
        namespace: Option<String>,
    ) -> NamedExpression<'a> {
        let var_name = self.formatter.fmt_param_name(field.name.as_str());
        let field_getter = if let Some(idx) = tuple_idx {
            format!("std::get<{idx}>(tuple)")
        } else {
            var_name.clone().into()
        };
        let expression: Cow<'_, str> = match &field.ty {
            // For mutable struct references, opaque references cannot be copy constructed. [`Self::gen_field_ty_decl`] makes these fields pointers,
            // so every field inside a struct that is capable of mutation, we ensure we have a carve-out to return as a pointer from C++ to C, rather than from a reference.
            Type::Opaque(op) if is_in_mutable_struct && !op.is_owned() => {
                if op.is_optional() {
                    format!("{field_getter}->AsFFI() : nullptr").into()
                } else {
                    format!("{field_getter}->AsFFI()").into()
                }
            }
            _ => self.gen_cpp_to_c_for_type(&field.ty, field_getter.into(), None, namespace),
        };

        NamedExpression {
            var_name,
            expression,
        }
    }

    /// Generates one or two C++ expressions that convert from a C++ type to the corresponding C type.
    ///
    /// Returns a `PartiallyNamedExpression` whose `suffix` is either empty, `_data`, or `_size` for
    /// referencing fields of the C struct.
    pub(super) fn gen_cpp_to_c_for_type<'a, P: TyPosition>(
        &mut self,
        ty: &Type<P>,
        cpp_name: Cow<'a, str>,
        method_abi_name: Option<String>,
        namespace: Option<String>,
    ) -> Cow<'a, str> {
        let lib_name_ns_prefix = &self.formatter.lib_name_ns_prefix;
        match *ty {
            Type::Primitive(..) => cpp_name.clone(),
            Type::Opaque(ref op) if op.is_optional() => {
                format!("{cpp_name} ? {cpp_name}->AsFFI() : nullptr").into()
            }
            Type::Opaque(ref path) if path.is_owned() => format!("{cpp_name}->AsFFI()").into(),
            Type::Opaque(..) => format!("{cpp_name}.AsFFI()").into(),
            Type::Struct(ref s) => {
                let attrs = match self.c.tcx.resolve_type(s.id()) {
                    TypeDef::OutStruct(s) => &s.attrs,
                    TypeDef::Struct(s) => &s.attrs,
                    _ => unreachable!(),
                };

                if attrs.tuple && matches!(s.owner(), MaybeOwn::Own) {
                    let type_name = self.formatter.fmt_type_name(s.id());
                    return format!("{type_name}::AsTupleFFI({cpp_name})").into();
                }

                if attrs.abi_compatible {
                    if let MaybeOwn::Borrow(borrow) = s.owner() {
                        let c_name = self.formatter.namespace_c_name(
                            s.id().into(),
                            &self.formatter.fmt_type_name_unnamespaced(s.id()),
                        );
                        return match borrow.mutability {
                            Mutability::Immutable => {
                                format!("reinterpret_cast<const {c_name}*>(&{cpp_name})")
                            }
                            Mutability::Mutable => {
                                format!("reinterpret_cast<{c_name}*>(&{cpp_name})")
                            }
                        }
                        .into();
                    }
                }
                format!("{cpp_name}.AsFFI()").into()
            }
            Type::Enum(..) => format!("{cpp_name}.AsFFI()").into(),
            Type::Slice(Slice::Strs(encoding)) => {
                // This cast is valid as diplomat::string_view_for_slice is used to ensure correct layout
                let str_view = self.c.formatter.fmt_str_view_name(encoding);
                format!(
                    "{{reinterpret_cast<const {str_view}*>({cpp_name}.data()), {cpp_name}.size()}}"
                )
                .into()
            }
            Type::Slice(Slice::Struct(b, ref st)) => {
                let mutability = if b.mutability().is_mutable() {
                    ""
                } else {
                    "const "
                };
                let c_name = self.formatter.namespace_c_name(
                    st.id().into(),
                    &self.formatter.fmt_type_name_unnamespaced(st.id()),
                );
                format!(
                    "{{reinterpret_cast<{mutability}{c_name}*>({cpp_name}.data()), {cpp_name}.size()}}",

                )
                .into()
            }
            Type::Slice(Slice::Enum(b, ref enm)) => {
                let mutability = if b.mutability().is_mutable() {
                    ""
                } else {
                    "const "
                };
                let id: hir::TypeId = enm.tcx_id.into();
                let c_name = self
                    .formatter
                    .namespace_c_name(id.into(), &self.formatter.fmt_type_name_unnamespaced(id));
                format!(
                    "{{reinterpret_cast<{mutability}{c_name}*>({cpp_name}.data()), {cpp_name}.size()}}",
                )
                .into()
            }
            Type::Slice(Slice::Opaque(b, ref op)) => format!(
                "{{reinterpret_cast<{}{}**>({cpp_name}.data()), {cpp_name}.size()}}",
                if b.mutability().is_mutable() {
                    ""
                } else {
                    "const "
                },
                self.formatter.namespace_c_name(
                    op.id().into(),
                    &self.formatter.fmt_type_name_unnamespaced(op.id())
                )
            )
            .into(),
            Type::Slice(Slice::Str(None, _) | Slice::Primitive(MaybeOwn::Own, _)) => {
                if method_abi_name.is_none() {
                    self.errors.push_error(
                        "Owned slices in struct fields are not supported in nanobind".into(),
                    );
                }
                format!("{{{lib_name_ns_prefix}diplomat::copy_to_rust({cpp_name}.data(), {cpp_name}.size()), {cpp_name}.size()}}").into()
            }
            Type::Slice(..) => format!("{{{cpp_name}.data(), {cpp_name}.size()}}").into(),
            Type::DiplomatOption(ref inner) => {
                let conversion = self.gen_cpp_to_c_for_type(
                    inner,
                    format!("{cpp_name}.value()").into(),
                    method_abi_name,
                    namespace,
                );
                let copt = self.c.gen_ty_name(ty, &mut Default::default());
                format!("{cpp_name}.has_value() ? ({copt}{{ {{ {conversion} }}, true }}) : ({copt}{{ {{}}, false }})").into()
            }
            Type::Callback(ref c) => {
                let run_callback = match c.get_output_type().unwrap() {
                    ReturnType::Fallible(ref ok, ref err) => {
                        let ok_type_name = match ok {
                            hir::SuccessType::Unit => "std::monostate".into(),
                            hir::SuccessType::OutType(o) => self.gen_type_name(o),
                            _ => unreachable!("unknown AST/HIR variant"),
                        };

                        let err_type_name = match err {
                            Some(o) => self.gen_type_name(o),
                            None => "std::monostate".into(),
                        };

                        let return_type = self.formatter.fmt_c_api_callback_ret(
                            namespace,
                            method_abi_name.unwrap(),
                            &cpp_name,
                        );

                        self.formatter.fmt_run_callback_converter(
                            &cpp_name,
                            "c_run_callback_result",
                            vec![&ok_type_name, &err_type_name, &return_type],
                        )
                    }
                    ReturnType::Nullable(ref success) => {
                        let type_name = match success {
                            hir::SuccessType::Unit => "std::monostate".into(),
                            hir::SuccessType::OutType(o) => self.gen_type_name(o),
                            _ => unreachable!("unknown AST/HIR variant"),
                        };

                        let return_type = self.formatter.fmt_c_api_callback_ret(
                            namespace,
                            method_abi_name.unwrap(),
                            &cpp_name,
                        );
                        self.formatter.fmt_run_callback_converter(
                            &cpp_name,
                            "c_run_callback_diplomat_option",
                            vec![&type_name, &return_type],
                        )
                    }
                    ReturnType::Infallible(SuccessType::OutType(Type::Opaque(o))) => {
                        let opaque_type = self
                            .c
                            .formatter
                            .fmt_type_name_maybe_namespaced(o.tcx_id.into());
                        let ptr_ty = self.c.formatter.fmt_ptr(&opaque_type, o.owner.mutability);
                        self.formatter.fmt_run_callback_converter(
                            &cpp_name,
                            "c_run_callback_diplomat_opaque",
                            vec![&ptr_ty],
                        )
                    }
                    _ => format!(
                        "{lib_name_ns_prefix}diplomat::fn_traits({cpp_name}).c_run_callback"
                    ),
                };
                format!("{{new decltype({cpp_name})(std::move({cpp_name})), {run_callback}, {lib_name_ns_prefix}diplomat::fn_traits({cpp_name}).c_delete}}",).into()
            }
            Type::ImplTrait(..) => format!("{cpp_name}.release()->AsFFI()").into(),
            _ => unreachable!("unknown AST/HIR variant"),
        }
    }

    /// Generates the C++ type name of a return type.
    ///
    /// is_generic_write is whether we are generating the method that returns a string or
    /// operates on a Writeable
    pub(crate) fn gen_cpp_return_type_name<P: hir::TyPosition>(
        &mut self,
        result_ty: &ReturnType<P>,
        is_generic_write: bool,
    ) -> Cow<'ccx, str> {
        let lib_name_ns_prefix = &self.formatter.lib_name_ns_prefix;
        match *result_ty {
            ReturnType::Infallible(SuccessType::Unit) => "void".into(),
            ReturnType::Infallible(SuccessType::Write(..)) if is_generic_write => "void".into(),
            ReturnType::Infallible(SuccessType::Write(prim)) => {
                self.formatter.fmt_write_success_type(prim)
            }
            ReturnType::Infallible(SuccessType::OutType(ref o)) => self.gen_type_name(o),
            ReturnType::Fallible(ref ok, ref err) => {
                let ok_type_name = match ok {
                    SuccessType::Write(..) if is_generic_write => "std::monostate".into(),
                    SuccessType::Write(prim) => self.formatter.fmt_write_success_type(*prim),
                    SuccessType::Unit => "std::monostate".into(),
                    SuccessType::OutType(o) => self.gen_type_name(o),
                    _ => unreachable!("unknown AST/HIR variant"),
                };
                let err_type_name = match err {
                    Some(o) => self.gen_type_name(o),
                    None => "std::monostate".into(),
                };
                format!("{lib_name_ns_prefix}diplomat::result<{ok_type_name}, {err_type_name}>")
                    .into()
            }
            ReturnType::Nullable(ref ty) => {
                let type_name = match ty {
                    SuccessType::Write(..) if is_generic_write => "std::monostate".into(),
                    SuccessType::Write(prim) => self.formatter.fmt_write_success_type(*prim),
                    SuccessType::Unit => "std::monostate".into(),
                    SuccessType::OutType(o) => self.gen_type_name(o),
                    _ => unreachable!("unknown AST/HIR variant"),
                };
                self.formatter.fmt_optional(&type_name).into()
            }
            _ => unreachable!("unknown AST/HIR variant"),
        }
    }

    /// Generates a C++ expression that converts from a C field to the corresponding C++ field.
    ///
    /// `c_struct_access` should be code for referencing a field of the C struct.
    /// `is_in_mutable_struct` notes if the struct definition can be mutated by methods (some field types are altered if this is true).
    fn gen_c_to_cpp_for_field<'a, P: TyPosition>(
        &self,
        c_struct_access: &str,
        is_in_mutable_struct: bool,
        field: &'a hir::StructField<P>,
    ) -> NamedExpression<'a> {
        let var_name = self.formatter.fmt_param_name(field.name.as_str());
        let field_getter = format!("{c_struct_access}{var_name}");
        let expression: Cow<'_, str> = match &field.ty {
            // For mutable struct references, opaque references cannot be copy constructed. [`Self::gen_field_ty_decl`] makes these fields pointers,
            // so every field inside a struct that is capable of mutation, we ensure we have a carve-out to grab as a pointer from C to C++, rather than a reference.
            Type::Opaque(op) if is_in_mutable_struct && !op.is_owned() => {
                let type_name = self.formatter.fmt_type_name(op.id());
                let var_name = self.formatter.fmt_identifier(field_getter.into());
                let convert = if op.owner.mutability().is_some_and(|i| i.is_immutable()) {
                    format!("({type_name}*)")
                } else {
                    "".into()
                };
                format!("{convert}{type_name}::FromFFI({var_name})").into()
            }
            _ => self.gen_c_to_cpp_for_type(&field.ty, field_getter.into()),
        };
        NamedExpression {
            var_name,
            expression,
        }
    }

    /// Generates a C++ expression that converts from a C type to the corresponding C++ type.
    ///
    /// If the type is a slice, this function assumes that `{var_name}_data` and `{var_name}_size` resolve
    /// to valid expressions referencing the two different C variables for the pointer and the length.
    fn gen_c_to_cpp_for_type<'a, P: TyPosition>(
        &self,
        ty: &Type<P>,
        var_name: Cow<'a, str>,
    ) -> Cow<'a, str> {
        let var_name = self.formatter.fmt_identifier(var_name);

        match *ty {
            Type::Primitive(..) => var_name,
            Type::Opaque(ref op) if op.owner.is_owned() => {
                let id = op.tcx_id.into();
                let type_name = self.formatter.fmt_type_name(id);
                // Note: The impl file is imported in gen_type_name().
                format!("std::unique_ptr<{type_name}>({type_name}::FromFFI({var_name}))").into()
            }
            Type::Opaque(ref op) if op.is_optional() => {
                let id = op.tcx_id.into();
                let type_name = self.formatter.fmt_type_name(id);
                if op.is_owned() {
                    // Note: The impl file is imported in gen_type_name().
                    format!("{var_name} ? {{ *{type_name}::FromFFI({var_name}) }} : std::nullopt")
                        .into()
                } else {
                    format!("{type_name}::FromFFI({var_name})").into()
                }
            }
            Type::Opaque(ref op) => {
                let id = op.tcx_id.into();
                let type_name = self.formatter.fmt_type_name(id);
                // Note: The impl file is imported in gen_type_name().
                format!("*{type_name}::FromFFI({var_name})").into()
            }
            Type::Struct(ref st) => {
                let (is_zst, is_tuple) = match self.c.tcx.resolve_type(ty.id().unwrap()) {
                    TypeDef::Struct(s) => (s.fields.is_empty(), s.attrs.tuple),
                    TypeDef::OutStruct(s) => (s.fields.is_empty(), s.attrs.tuple),
                    _ => (false, false),
                };

                let id = st.id();
                let type_name = self.formatter.fmt_type_name(id);

                if is_tuple && matches!(st.owner(), MaybeOwn::Own) {
                    format!("{type_name}::TupleFromFFI({var_name})").into()
                } else if is_zst {
                    format!("{type_name} {{}}").into()
                } else {
                    // Note: The impl file is imported in gen_type_name().
                    format!("{type_name}::FromFFI({var_name})").into()
                }
            }
            Type::Enum(ref e) => {
                let id = e.tcx_id.into();
                let type_name = self.formatter.fmt_type_name(id);
                // Note: The impl file is imported in gen_type_name().
                format!("{type_name}::FromFFI({var_name})").into()
            }
            Type::Slice(hir::Slice::Str(_, encoding)) => {
                let string_view = self.formatter.fmt_borrowed_str(encoding);
                format!("{string_view}({var_name}.data, {var_name}.len)").into()
            }
            Type::Slice(hir::Slice::Primitive(b, p)) => {
                let prim_name = self.formatter.fmt_primitive_as_c(p);
                let span = self
                    .formatter
                    .fmt_borrowed_slice(&prim_name, b.mutability());
                format!("{span}({var_name}.data, {var_name}.len)").into()
            }
            Type::Slice(hir::Slice::Struct(b, ref st_ty)) => {
                let mt = b.mutability();
                let st_name = self.formatter.fmt_type_name(st_ty.id());
                let span = self.formatter.fmt_borrowed_slice(&st_name, mt);
                format!(
                    "{span}(reinterpret_cast<{}{st_name}*>({var_name}.data), {var_name}.len)",
                    if mt.is_mutable() { "" } else { "const " }
                )
                .into()
            }
            Type::Slice(hir::Slice::Enum(b, ref enm_ty)) => {
                let mt = b.mutability();
                let enm_name = self.formatter.fmt_type_name(enm_ty.tcx_id.into());
                let span = self.formatter.fmt_borrowed_slice(&enm_name, mt);
                format!(
                    "{span}(reinterpret_cast<{}{enm_name}*>({var_name}.data), {var_name}.len)",
                    if mt.is_mutable() { "" } else { "const " }
                )
                .into()
            }
            Type::DiplomatOption(ref inner) => {
                let conversion = self.gen_c_to_cpp_for_type(inner, format!("{var_name}.ok").into());
                format!("{var_name}.is_ok ? std::optional({conversion}) : std::nullopt").into()
            }
            _ => unreachable!("unknown AST/HIR variant"),
        }
    }

    /// Generates a C++ expression that converts from a C return type to the corresponding C++ return type.
    ///
    /// If the type is `SuccessType::Write`, this function assumes that there is a variable named `output` in scope.
    pub(super) fn gen_c_to_cpp_for_return_type<'a>(
        &mut self,
        result_ty: &ReturnType,
        var_name: Cow<'a, str>,
        is_generic_write: bool,
    ) -> Option<Cow<'a, str>> {
        let lib_name_ns_prefix = &self.formatter.lib_name_ns_prefix;
        match *result_ty {
            ReturnType::Infallible(SuccessType::Unit) => None,
            ReturnType::Infallible(SuccessType::Write(..)) if is_generic_write => None,
            ReturnType::Infallible(SuccessType::Write(..)) => Some("std::move(output)".into()),
            ReturnType::Infallible(SuccessType::OutType(ref out_ty)) => {
                Some(self.gen_c_to_cpp_for_type(out_ty, var_name))
            }
            ReturnType::Fallible(ref ok, ref err) => {
                let ok_type_name = match ok {
                    SuccessType::Write(..) if is_generic_write => "std::monostate".into(),
                    SuccessType::Write(prim) => self.formatter.fmt_write_success_type(*prim),
                    SuccessType::Unit => "std::monostate".into(),
                    SuccessType::OutType(ref o) => self.gen_type_name(o),
                    _ => unreachable!("unknown AST/HIR variant"),
                };
                let err_type_name = match err {
                    Some(o) => self.gen_type_name(o),
                    None => "std::monostate".into(),
                };
                let ok_conversion = match ok {
                    SuccessType::Write(..) if is_generic_write => "".into(),
                    // Note: the `output` variable is a string/vector initialized in the template
                    SuccessType::Write(..) => "std::move(output)".into(),
                    SuccessType::Unit => "".into(),
                    SuccessType::OutType(ref o) => {
                        self.gen_c_to_cpp_for_type(o, format!("{var_name}.ok").into())
                    }
                    _ => unreachable!("unknown AST/HIR variant"),
                };
                let err_conversion = match err {
                    Some(o) => self.gen_c_to_cpp_for_type(o, format!("{var_name}.err").into()),
                    None => "".into(),
                };
                Some(
                    format!("{var_name}.is_ok ? {lib_name_ns_prefix}diplomat::result<{ok_type_name}, {err_type_name}>({lib_name_ns_prefix}diplomat::Ok<{ok_type_name}>({ok_conversion})) : {lib_name_ns_prefix}diplomat::result<{ok_type_name}, {err_type_name}>({lib_name_ns_prefix}diplomat::Err<{err_type_name}>({err_conversion}))").into()
                )
            }
            ReturnType::Nullable(ref ty) => {
                let type_name = match ty {
                    SuccessType::Write(..) if is_generic_write => "std::monostate".into(),
                    SuccessType::Write(prim) => self.formatter.fmt_write_success_type(*prim),
                    SuccessType::Unit => "std::monostate".into(),
                    SuccessType::OutType(o) => self.gen_type_name(o),
                    _ => unreachable!("unknown AST/HIR variant"),
                };

                let conversion = match ty {
                    SuccessType::Write(..) if is_generic_write => "".into(),
                    // Note: the `output` variable is a string/vector initialized in the template
                    SuccessType::Write(..) => "std::move(output)".into(),
                    SuccessType::Unit => "".into(),
                    SuccessType::OutType(ref o) => {
                        self.gen_c_to_cpp_for_type(o, format!("{var_name}.ok").into())
                    }
                    _ => unreachable!("unknown AST/HIR variant"),
                };

                Some(format!("{var_name}.is_ok ? std::optional<{type_name}>({conversion}) : std::nullopt").into())
            }
            _ => unreachable!("unknown AST/HIR variant"),
        }
    }
}
