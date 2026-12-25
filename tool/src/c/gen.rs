use super::formatter::CFormatter;
use super::header::Header;
use crate::ErrorStore;
use askama::Template;
use diplomat_core::hir::{
    self, CallbackInstantiationFunctionality, MaybeOwn, OpaqueOwner, StructPathLike, TraitIdGetter,
    TyPosition, Type, TypeDef, TypeId,
};
use diplomat_core::hir::{ReturnType, SuccessType, TypeContext};
use std::borrow::Cow;

#[derive(Template)]
#[template(path = "c/enum.h.jinja", escape = "none")]
struct EnumTemplate<'a> {
    ty: &'a hir::EnumDef,
    fmt: &'a CFormatter<'a>,
    ty_name: &'a str,
    is_for_cpp: bool,
    is_sliceable: bool,
}

#[derive(Template)]
#[template(path = "c/struct.h.jinja", escape = "none")]
struct StructTemplate<'a> {
    ty_name: Cow<'a, str>,
    fields: Vec<(Cow<'a, str>, Cow<'a, str>)>,
    is_for_cpp: bool,
    is_sliceable: bool,
}

#[derive(Template)]
#[template(path = "c/trait.h.jinja", escape = "none")]
struct TraitTemplate<'a> {
    trt_name: Cow<'a, str>,
    method_sigs: Vec<String>,
    trait_structs: Vec<String>,
    is_for_cpp: bool,
}

#[derive(Template)]
#[template(path = "c/opaque.h.jinja", escape = "none")]
struct OpaqueTemplate<'a> {
    ty_name: Cow<'a, str>,
    is_for_cpp: bool,
    is_sliced: bool,
}

#[derive(Template, Default)]
#[template(path = "c/func_block.h.jinja", escape = "none")]
/// Represents a block of functions. Can belong to a method, or just a list of free functions.
pub struct FuncBlockTemplate<'a> {
    pub methods: Vec<MethodInfo<'a>>,
    pub cb_structs_and_defs: Vec<CallbackAndStructDef>,
    pub is_for_cpp: bool,
    pub ty_name: Option<Cow<'a, str>>,
    pub dtor_name: Option<&'a str>,
}

/// The formatted C representation of a Rust method.
/// Created for [`FuncBlockTemplate`] to use in generation.
pub struct MethodInfo<'a> {
    return_ty: Cow<'a, str>,
    params: String,
    abi_name: &'a str,
}

/// Like [MethodInfo], but for callbacks (as such, no ABI names).
pub struct CallbackInfo<'a> {
    pub return_ty: Cow<'a, str>,
    /// A list of the types only.
    pub params: Vec<Cow<'a, str>>,
}

/// Information of the method signatures found on a trait.
/// Used by the C++ backend to use typing to determine how to convert from the C ABI to the given language.
pub struct TraitInfo<'a> {
    pub methods: Vec<CallbackInfo<'a>>,
}

/// Information for constructing a C struct required for callback return informatioon.
#[derive(Clone)]
pub struct CallbackAndStructDef {
    name: String,
    params_types: String,
    return_type: String,
    return_struct: Option<String>,
}

/// The context used for generating a particular type/func
///
/// Also used by C++ generation code
pub struct ItemGenContext<'cx, 'tcx, 'header> {
    pub tcx: &'tcx TypeContext,
    pub formatter: &'cx CFormatter<'tcx>,
    pub errors: &'cx ErrorStore<'tcx, String>,
    pub is_for_cpp: bool,
    pub decl_header_path: &'header str,
    pub impl_header_path: &'header str,
}

impl<'tcx> ItemGenContext<'_, 'tcx, '_> {
    pub fn gen_enum_def(&self, id: hir::EnumId) -> Header {
        let def = self.tcx.resolve_enum(id);
        let mut decl_header = Header::new(self.decl_header_path.to_owned(), self.is_for_cpp);
        let ty_name = self.formatter.fmt_type_name(id.into());
        EnumTemplate {
            ty: def,
            fmt: self.formatter,
            ty_name: &ty_name,
            is_for_cpp: self.is_for_cpp,
            is_sliceable: def.attrs.abi_compatible && def.usage.sliced,
        }
        .render_into(&mut decl_header)
        .unwrap();

        decl_header
    }

    pub fn gen_opaque_def(&self, id: hir::OpaqueId) -> Header {
        let mut decl_header = Header::new(self.decl_header_path.to_owned(), self.is_for_cpp);
        let ty_name = self.formatter.fmt_type_name(id.into());
        OpaqueTemplate {
            ty_name,
            is_for_cpp: self.is_for_cpp,
            is_sliced: self.tcx.resolve_opaque(id).usage.sliced,
        }
        .render_into(&mut decl_header)
        .unwrap();

        decl_header
    }

    pub fn gen_struct_def<P: TyPosition>(&self, id: P::StructId) -> Header {
        let mut decl_header = Header::new(self.decl_header_path.to_owned(), self.is_for_cpp);
        let ty_name = self.formatter.fmt_type_name(id.into());
        let mut fields = vec![];
        let mut cb_structs_and_defs = vec![];

        let def = P::resolve_struct(self.tcx, id);
        for field in P::get_fields(def) {
            self.report_error_if_unsupported_type(&field.ty);
            fields.push(self.gen_ty_decl(
                &field.ty,
                field.name.as_str(),
                &mut decl_header,
                None,
                &mut cb_structs_and_defs, // for now this gets ignored, there are no callbacks in struct fields
            ));
        }

        StructTemplate {
            ty_name,
            fields,
            is_for_cpp: self.is_for_cpp,
            is_sliceable: def.attrs.abi_compatible && def.usage.sliced,
        }
        .render_into(&mut decl_header)
        .unwrap();

        decl_header
    }

    pub fn gen_trait_def(&self, id: hir::TraitId) -> (TraitInfo<'tcx>, Header) {
        let def = self.tcx.resolve_trait(id);
        let mut decl_header = Header::new(self.decl_header_path.to_owned(), self.is_for_cpp);
        let trt_name = self.formatter.fmt_trait_name(id);

        let mut trait_structs = vec![];
        let mut method_sigs = vec![];
        let mut trait_methods = vec![];
        for m in &def.methods {
            let _guard = m
                .name
                .as_ref()
                .map(|name| self.errors.set_context_method(name.into()));
            for param in &m.params {
                self.report_error_if_unsupported_type(&param.ty);
            }
            self.report_error_if_unsupported_return_type(&m.output);
            let mut param_types: Vec<Cow<'tcx, str>> = m
                .params
                .iter()
                .map(|param| self.gen_ty_name(&param.ty, &mut decl_header))
                .collect();
            param_types.insert(0, "void*".into());

            let ret_type = match &*m.output {
                ReturnType::Infallible(SuccessType::Unit) => "void".into(),
                ReturnType::Infallible(SuccessType::OutType(ref o)) => {
                    self.gen_ty_name(o, &mut decl_header)
                }
                ReturnType::Fallible(ref ok, _) | ReturnType::Nullable(ref ok) => {
                    // Result<T, ()> and Option<T> are the same on the ABI
                    let err = if let ReturnType::Fallible(_, Some(ref e)) = &*m.output {
                        Some(e)
                    } else {
                        None
                    };
                    let ok_ty = match ok {
                        SuccessType::Unit => None,
                        SuccessType::OutType(o) => Some(o),
                        _ => unreachable!("unknown AST/HIR variant"),
                    };
                    let name = m.name.as_ref().unwrap().as_str();

                    trait_structs.push(format!(
                        "{};",
                        self.gen_result_ty_struct(name, ok_ty, err, &mut decl_header,)
                    ));

                    format!("{name}_result").into()
                }
                _ => unreachable!("unknown AST/HIR variant"),
            };

            trait_methods.push(CallbackInfo {
                return_ty: ret_type.clone(),
                params: param_types.clone(),
            });

            method_sigs.push(format!(
                "{} (*run_{}_callback)({});",
                ret_type,
                m.name.as_ref().unwrap().as_str(),
                param_types.join(", ")
            ));
        }

        TraitTemplate {
            trt_name,
            method_sigs,
            trait_structs,
            is_for_cpp: self.is_for_cpp,
        }
        .render_into(&mut decl_header)
        .unwrap();

        (
            TraitInfo {
                methods: trait_methods,
            },
            decl_header,
        )
    }

    pub fn gen_function_impls(
        &self,
        associated_type: Option<hir::TypeId>,
        methods_iter: impl Iterator<Item = &'tcx hir::Method>,
    ) -> Header {
        let mut impl_header = Header::new(self.impl_header_path.to_owned(), self.is_for_cpp);
        let mut methods = vec![];
        let mut cb_structs_and_defs = vec![];

        for method in methods_iter {
            if method.attrs.disable {
                // Skip method if disabled
                continue;
            }
            let _guard = self.errors.set_context_method((&method.name).into());
            for param in &method.params {
                self.report_error_if_unsupported_type(&param.ty);
            }
            self.report_error_if_unsupported_return_type(&method.output);
            let (method_chunk, callback_defs) = self.gen_method(method, &mut impl_header);
            methods.push(method_chunk);
            cb_structs_and_defs.extend_from_slice(&callback_defs);
        }

        let dtor_name = if let Some(TypeId::Opaque(opaque_id)) = associated_type {
            let opaque = self.tcx.resolve_opaque(opaque_id);
            Some(opaque.dtor_abi_name.as_str())
        } else {
            None
        };

        if !methods.is_empty() || !cb_structs_and_defs.is_empty() || dtor_name.is_some() {
            let ty_name = associated_type.map(|id| self.formatter.fmt_type_name(id));

            let funcs = FuncBlockTemplate {
                methods,
                cb_structs_and_defs,
                is_for_cpp: self.is_for_cpp,
                ty_name,
                dtor_name,
            };

            funcs.render_into(&mut impl_header).unwrap();
        }
        impl_header
    }

    // Generate a block of implementations for functions on any given type
    pub fn gen_impl(&self, id: hir::TypeId) -> Header {
        let ty = self.tcx.resolve_type(id);
        let _guard = self.errors.set_context_ty(ty.name_with_span().into());

        let mut impl_header = self.gen_function_impls(Some(id), ty.methods().iter());

        // The decl header will be included as a separate item, ensure it's not one of the general includes
        impl_header.decl_include = Some(self.decl_header_path.to_owned());
        impl_header.includes.remove(self.decl_header_path);

        // In some cases like generating decls for `self` parameters,
        // a header will get its own includes. Instead of
        // trying to avoid pushing them, it's cleaner to just pull them out
        // once done
        impl_header.includes.remove(self.impl_header_path);

        impl_header
    }

    pub fn gen_method(
        &self,
        method: &'tcx hir::Method,
        header: &mut Header,
    ) -> (MethodInfo<'tcx>, Vec<CallbackAndStructDef>) {
        use diplomat_core::hir::{ReturnType, SuccessType};
        let abi_name = method.abi_name.as_str();
        // Right now these are the same, but we may eventually support renaming
        // and should be sure to use method_name when naming the result type
        let method_name = abi_name;
        let mut param_decls = Vec::new();
        let mut cb_structs_and_defs = vec![];
        if let Some(ref self_ty) = method.param_self {
            let self_ty = self_ty.ty.clone().into();
            param_decls.push(self.gen_ty_decl(
                &self_ty,
                "self",
                header,
                Some(abi_name.into()),
                &mut cb_structs_and_defs,
            ))
        }

        for param in &method.params {
            param_decls.push(self.gen_ty_decl(
                &param.ty,
                param.name.as_str(),
                header,
                Some(abi_name.into()),
                &mut cb_structs_and_defs,
            ));
        }

        let return_ty: Cow<str> = match method.output {
            ReturnType::Infallible(SuccessType::Unit) => "void".into(),
            ReturnType::Infallible(SuccessType::Write(..)) => {
                param_decls.push((
                    format!("{}*", self.formatter.fmt_write_name()).into(),
                    "write".into(),
                ));
                "void".into()
            }
            ReturnType::Infallible(SuccessType::OutType(ref o)) => self.gen_ty_name(o, header),
            ReturnType::Fallible(ref ok, _) | ReturnType::Nullable(ref ok) => {
                // Result<T, ()> and Option<T> are the same on the ABI
                let err = if let ReturnType::Fallible(_, Some(ref e)) = method.output {
                    Some(e)
                } else {
                    None
                };
                let ok_ty = match ok {
                    SuccessType::Write(..) => {
                        param_decls.push((
                            format!("{}*", self.formatter.fmt_write_name()).into(),
                            "write".into(),
                        ));
                        None
                    }
                    SuccessType::Unit => None,
                    SuccessType::OutType(o) => Some(o),
                    _ => unreachable!("unknown AST/HIR variant"),
                };
                self.gen_result_ty(method_name, ok_ty, err, header).into()
            }
            _ => unreachable!("unknown AST/HIR variant"),
        };

        use itertools::Itertools;
        let params = if !param_decls.is_empty() {
            param_decls
                .into_iter()
                .map(|(ty, name)| {
                    format!("{ty} {name}", name = self.formatter.fmt_identifier(name))
                })
                .join(", ")
        } else {
            "void".to_owned()
        };

        (
            MethodInfo {
                abi_name,
                return_ty,
                params,
            },
            cb_structs_and_defs,
        )
    }

    fn gen_result_ty_struct<P: hir::TyPosition>(
        &self,
        fn_name: &str,
        ok_ty: Option<&hir::Type<P>>,
        err_ty: Option<&hir::Type<P>>,
        header: &mut Header,
    ) -> String {
        let ok_ty = ok_ty.filter(|t| {
            let Type::Struct(s) = t else {
                return true;
            };

            match self.tcx.resolve_type(s.id()) {
                TypeDef::Struct(s) => !s.fields.is_empty(),
                TypeDef::OutStruct(s) => !s.fields.is_empty(),
                _ => unreachable!("unknown AST/HIR variant"),
            }
        });

        let err_ty = err_ty.filter(|t| {
            let Type::Struct(s) = t else {
                return true;
            };
            match self.tcx.resolve_type(s.id()) {
                TypeDef::Struct(s) => !s.fields.is_empty(),
                TypeDef::OutStruct(s) => !s.fields.is_empty(),
                _ => unreachable!("unknown AST/HIR variant"),
            }
        });

        let ok_line = if let Some(ok) = ok_ty {
            let ok_name = self.gen_ty_name(ok, header);
            format!("{ok_name} ok;")
        } else {
            "".into()
        };
        let err_line = if let Some(err) = err_ty {
            let err_name = self.gen_ty_name(err, header);
            format!("{err_name} err;")
        } else {
            "".into()
        };

        let union_def = if ok_ty.is_some() || err_ty.is_some() {
            format!("union {{{ok_line} {err_line}}};")
        } else {
            "".into()
        };
        format!("typedef struct {fn_name}_result {{{union_def} bool is_ok;}} {fn_name}_result")
    }

    pub(super) fn gen_result_ty<P: hir::TyPosition>(
        &self,
        fn_name: &str,
        ok_ty: Option<&hir::Type<P>>,
        err_ty: Option<&hir::Type<P>>,
        header: &mut Header,
    ) -> String {
        // We can't use an anonymous struct here: C++ doesn't like producing those in return types
        // Instead we name it something unique per-function. This is a bit ugly but works just fine.
        format!(
            "{};\n{fn_name}_result",
            self.gen_result_ty_struct(fn_name, ok_ty, err_ty, header)
        )
    }

    fn report_error_if_unsupported_primitive(&self, primitive: hir::PrimitiveType) {
        if let hir::PrimitiveType::Int128(ty) = primitive {
            self.errors
                .push_error(format!("{} is not supported in the C ABI.", ty.as_str()));
        }
    }

    fn report_error_if_unsupported_type<P: TyPosition>(&self, ty: &Type<P>) {
        match ty {
            Type::Primitive(primitive) => self.report_error_if_unsupported_primitive(*primitive),
            Type::Slice(hir::Slice::Primitive(_, primitive)) => {
                self.report_error_if_unsupported_primitive(*primitive)
            }
            Type::DiplomatOption(inner) => {
                if matches!(
                    inner.as_ref(),
                    Type::Slice(hir::Slice::Strs(hir::StringEncoding::Utf8))
                ) {
                    self.errors.push_error(
                        "Optional validated UTF-8 string slices are not supported in the C ABI."
                            .into(),
                    );
                } else {
                    self.report_error_if_unsupported_type(inner);
                }
            }
            Type::Callback(callback) => {
                if let Ok(inputs) = callback.get_inputs() {
                    for input in inputs {
                        self.report_error_if_unsupported_type(&input.ty);
                    }
                }
                if let Ok(output) = callback.get_output_type() {
                    self.report_error_if_unsupported_return_type(output);
                }
            }
            _ => {}
        }
    }

    fn report_error_if_unsupported_success_type<P: TyPosition>(&self, ty: &SuccessType<P>) {
        match ty {
            SuccessType::Write(hir::WriteType::Primitive(primitive)) if self.is_for_cpp => {
                self.report_error_if_unsupported_primitive(*primitive)
            }
            SuccessType::OutType(ty) => self.report_error_if_unsupported_type(ty),
            _ => {}
        }
    }

    fn report_error_if_unsupported_return_type<P: TyPosition>(&self, ty: &ReturnType<P>) {
        match ty {
            ReturnType::Infallible(success) | ReturnType::Nullable(success) => {
                self.report_error_if_unsupported_success_type(success)
            }
            ReturnType::Fallible(success, error) => {
                self.report_error_if_unsupported_success_type(success);
                if let Some(error) = error {
                    self.report_error_if_unsupported_type(error);
                }
            }
        }
    }

    /// Generates a decl for a given type, returned as (type, name)
    pub(super) fn gen_ty_decl<'a, P: TyPosition>(
        &self,
        ty: &Type<P>,
        ident: &'a str,
        header: &mut Header,
        method_abi_name: Option<String>,
        cb_structs_and_defs: &mut Vec<CallbackAndStructDef>,
    ) -> (Cow<'tcx, str>, Cow<'a, str>) {
        let param_name = self.formatter.fmt_param_name(ident);
        match ty {
            Type::Callback(some_cb) => {
                let cb_wrapper_type =
                    "Callback_".to_owned() + method_abi_name.unwrap().as_str() + "_" + ident;
                let params = some_cb.get_inputs().unwrap();
                let output_type = Box::new(some_cb.get_output_type().unwrap().clone());
                // this call generates any imports needed for param + output type(s)
                cb_structs_and_defs.push(self.gen_cb_param_wrapper_struct(
                    &cb_wrapper_type,
                    params,
                    &output_type,
                    header,
                ));
                (
                    cb_wrapper_type.clone().into(),
                    format!("{param_name}_cb_wrap").into(),
                )
            }
            Type::ImplTrait(t) => {
                let t_id = t.id();
                let trt_name_maybe_namespaced = self.gen_ty_name(ty, header);
                let res = self.tcx.resolve_trait(t_id);
                if res.attrs.disable {
                    self.errors.push_error(format!(
                        "Found usage of disabled trait {trt_name_maybe_namespaced}"
                    ))
                }

                let trait_name_unnamespaced = self.formatter.fmt_trait_name(t_id);
                (
                    self.formatter.diplomat_namespace_for_custom_type(
                        format!("DiplomatTraitStruct_{trait_name_unnamespaced}").into(),
                        res.attrs.namespace.as_deref(),
                    ),
                    format!("{param_name}_trait_wrap").into(),
                )
            }
            _ => {
                let ty = self.gen_ty_name(ty, header);
                (ty, param_name)
            }
        }
    }

    fn gen_cb_param_wrapper_struct(
        &self,
        cb_wrapper_type: &str,
        params: &[hir::CallbackParam],
        output_type: &hir::ReturnType<hir::InputOnly>,
        header: &mut Header,
    ) -> CallbackAndStructDef {
        let (return_type, maybe_st) = match output_type {
            ReturnType::Infallible(SuccessType::Unit) => ("void".into(), None),
            ReturnType::Infallible(SuccessType::OutType(ref o)) => {
                (self.gen_ty_name(o, header), None)
            }
            ReturnType::Fallible(ref ok, _) | ReturnType::Nullable(ref ok) => {
                // Result<T, ()> and Option<T> are the same on the ABI
                let err = if let ReturnType::Fallible(_, Some(ref e)) = output_type {
                    Some(e)
                } else {
                    None
                };
                let ok_ty = match ok {
                    SuccessType::Unit => None,
                    SuccessType::OutType(o) => Some(o),
                    _ => unreachable!("unknown AST/HIR variant"),
                };

                // In my testing with GCC, I could never find a way to define a struct within a struct definition that would make both the C++ and C compiler happy. So we're going to continue to name the return types ugly names:
                (
                    format!("{cb_wrapper_type}_result").into(),
                    Some(format!(
                        "{};",
                        self.gen_result_ty_struct(cb_wrapper_type, ok_ty, err, header)
                    )),
                )
            }
            _ => unreachable!("unknown AST/HIR variant"),
        };

        let params_types = params
            .iter()
            .map(|p| self.gen_ty_name(&p.ty, header).to_string())
            .collect::<Vec<String>>()
            .join(", ");

        CallbackAndStructDef {
            name: cb_wrapper_type.into(),
            params_types,
            return_struct: maybe_st,
            return_type: return_type.into(),
        }
    }

    // Generate the C code for referencing a particular type in the input position (i.e., not return types).
    // Handles adding imports and such as necessary
    pub fn gen_ty_name<P: TyPosition>(&self, ty: &Type<P>, header: &mut Header) -> Cow<'tcx, str> {
        let ty_name = match *ty {
            Type::Primitive(prim) => self.formatter.fmt_primitive_as_c(prim),
            Type::Opaque(ref op) => {
                let op_id: TypeId = op.tcx_id.into();
                let ty_name = self.formatter.fmt_type_name_maybe_namespaced(op_id.into());
                if self.tcx.resolve_type(op_id).attrs().disable {
                    self.errors
                        .push_error(format!("Found usage of disabled type {ty_name}"))
                }
                // unwrap_or(mut) since owned pointers need to not be const
                let mutability = op.owner.mutability().unwrap_or(hir::Mutability::Mutable);
                let ret = self.formatter.fmt_ptr(&ty_name, mutability);
                header
                    .includes
                    .insert(self.formatter.fmt_decl_header_path(op_id.into()));
                ret.into_owned().into()
            }
            Type::Struct(ref st) => {
                let st_id = st.id();
                let ty_name = self.formatter.fmt_type_name_maybe_namespaced(st_id.into());
                if self.tcx.resolve_type(st_id).attrs().disable {
                    self.errors
                        .push_error(format!("Found usage of disabled type {ty_name}"))
                }

                let header_path = self.formatter.fmt_decl_header_path(st_id.into());
                header.includes.insert(header_path);

                if let MaybeOwn::Borrow(borrow) = st.owner() {
                    let mt = borrow.mutability;
                    self.formatter.fmt_ptr(&ty_name, mt).into_owned().into()
                } else {
                    ty_name.clone()
                }
            }
            Type::Enum(ref e) => {
                let id: TypeId = e.tcx_id.into();
                let ty_name = self.formatter.fmt_type_name_maybe_namespaced(id.into());
                if self.tcx.resolve_type(id).attrs().disable {
                    self.errors
                        .push_error(format!("Found usage of disabled type {ty_name}"))
                }
                let header_path = self.formatter.fmt_decl_header_path(id.into());
                header.includes.insert(header_path);
                ty_name
            }
            Type::Slice(ref s) => match s {
                hir::Slice::Primitive(borrow, prim) => {
                    self.formatter.fmt_primitive_slice_name(*borrow, *prim)
                }
                hir::Slice::Struct(borrow, ref st_ty) => {
                    let st_id = st_ty.id();
                    let st_name = self.formatter.fmt_struct_slice_name::<P>(*borrow, st_ty);

                    if self.tcx.resolve_type(st_id).attrs().disable {
                        self.errors
                            .push_error(format!("Found usage of disabled type {st_name}"))
                    }

                    let header_path = self.formatter.fmt_decl_header_path(st_id.into());
                    header.includes.insert(header_path);

                    st_name
                }
                hir::Slice::Enum(borrow, ref enm_ty) => {
                    let enm_id: TypeId = enm_ty.tcx_id.into();
                    let enm_name = self.formatter.fmt_enum_slice_name(*borrow, enm_ty);

                    if self.tcx.resolve_type(enm_id).attrs().disable {
                        self.errors
                            .push_error(format!("Found usage of disabled type {enm_name}"))
                    }

                    let header_path = self.formatter.fmt_decl_header_path(enm_id.into());
                    header.includes.insert(header_path);

                    enm_name
                }
                hir::Slice::Opaque(borrow, ref op_ty) => {
                    let op_id = op_ty.id();
                    let op_name = self.formatter.fmt_type_slice_name(*borrow, op_id);

                    if self.tcx.resolve_type(op_id).attrs().disable {
                        self.errors
                            .push_error(format!("Found usage of disabled type {op_name}"));
                    }

                    let header_path = self.formatter.fmt_decl_header_path(op_id.into());
                    header.includes.insert(header_path);

                    op_name
                }
                hir::Slice::Str(_, encoding) => self.formatter.fmt_str_view_name(*encoding),
                hir::Slice::Strs(encoding) => self.formatter.fmt_strs_view_name(*encoding),
                &_ => unreachable!("unknown AST/HIR variant"),
            },
            Type::DiplomatOption(ref s) => {
                let inner = self.gen_ty_name(s, header);
                self.formatter.fmt_optional_type_name(s, &inner).into()
            }
            Type::ImplTrait(ref t) => {
                let t_id = t.id();
                let trt_name = self.formatter.fmt_type_name_maybe_namespaced(t_id.into());
                if self.tcx.resolve_trait(t_id).attrs.disable {
                    self.errors
                        .push_error(format!("Found usage of disabled trait {trt_name}"))
                }
                let ret = trt_name.clone();
                let header_path = self.formatter.fmt_decl_header_path(t_id.into());
                header.includes.insert(header_path);
                ret
            }
            _ => unreachable!("{}", format!("unknown AST/HIR variant: {:?}", ty)),
        };

        ty_name
    }
}
