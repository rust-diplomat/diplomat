use super::root_module::RootModule;
use super::PyFormatter;
use crate::config::Config;
use crate::cpp::ExtraCode;
use crate::read_custom_binding;
use crate::{cpp::ItemGenContext as CppItemGenContext, hir, ErrorStore};
use askama::Template;
use diplomat_core::hir::{
    IncludeLocation, IncludeSource, SymbolId, TraitDef, TraitId, TyPosition, Type, TypeId,
};
use std::borrow::Cow;
use std::collections::BTreeSet;
use std::collections::{BTreeMap, HashMap};

#[derive(Clone)]
pub(super) struct ParamInfo<'a> {
    pub(super) params: Vec<NamedType<'a, hir::InputOnly>>,
}

/// Information about how a specific overload in Nanobind is parsed.
pub(super) struct OverloadInfo<'a> {
    pub(super) parameters: ParamInfo<'a>,
    /// The name of the method we're calling to overload.
    /// By default, inherits the name of the method that is being overloaded.
    /// Currently used for constructor overloading (since not all constructors necessarily need to have the same function name)
    pub(super) method_name: Option<String>,
}

/// Everything needed for rendering a method.
pub(super) struct MethodInfo<'a> {
    /// HIR of the method being rendered
    pub(super) method: &'a hir::Method,
    /// The python method name
    pub(super) method_name: Cow<'a, str>,
    /// The C++ method name. May differ due to keyword renaming or other constraints.
    pub(super) cpp_method_name: Cow<'a, str>,
    // def statement to use - def, def_static, def_prop_ro, etc
    pub(super) def: String,
    /// The property name, if any
    pub(super) prop_name: Option<Cow<'a, str>>,
    // If this is a property, this is the associated setter's c++ method name
    pub(super) setter_name: Option<Cow<'a, str>>,
    /// The C++ names & types of the function params.
    /// Always required in case of overloading, and a few special methods.
    pub(super) param_decls: ParamInfo<'a>,
    // The lifetime annotation required for the method, if any. May be keep_alive<...> or reference_internal
    // Everything else is handled by the automatic behavior depending on return type.
    pub(super) lifetime_args: Option<Cow<'a, str>>,
    pub(super) overloads: Vec<OverloadInfo<'a>>,
    /// A quoted, escaped C++ string literal for this method's docstring, if it has docs.
    pub(super) docstring: Option<String>,
    /// If this has a callback which takes an Opaque& reference (so we can swap them out with pointers.)
    /// See https://github.com/rust-diplomat/diplomat/issues/1197 for more.
    pub(super) has_op_cb: bool,
}

/// A type name with a corresponding variable name, such as a struct field or a function parameter.
#[derive(Clone)]
pub(super) struct NamedType<'a, P: hir::TyPosition> {
    pub(super) name: Cow<'a, str>,
    pub(super) type_name: Cow<'a, str>,
    pub(super) ty: &'a hir::Type<P>,
    /// Default value (for method params, but could eventually be for structs).
    pub(crate) default_value: Option<hir::DefaultArgValue>,
    /// A quoted, escaped C++ string literal for this field's docstring, if it has docs.
    /// Only set for struct fields; method params don't carry their own doc comments.
    pub(super) docstring: Option<String>,
}

impl<'a, P: hir::TyPosition> NamedType<'a, P> {
    pub(super) fn default_value(&self) -> Option<&hir::DefaultArgValue> {
        self.default_value.as_ref()
    }
}

/// A method parameter as seen by the `params` macro in `method_params.cpp.jinja`.
pub(super) trait PyParam {
    fn has_default_value(&self) -> bool;

    fn is_optional(&self) -> bool;
}

impl PyParam for hir::Param {
    fn has_default_value(&self) -> bool {
        self.default_value().is_some()
    }

    fn is_optional(&self) -> bool {
        is_optional_type(&self.ty)
    }
}

impl<P: hir::TyPosition> PyParam for NamedType<'_, P> {
    fn has_default_value(&self) -> bool {
        self.default_value.is_some()
    }

    fn is_optional(&self) -> bool {
        is_optional_type(self.ty)
    }
}

fn is_optional_type<P: hir::TyPosition>(ty: &hir::Type<P>) -> bool {
    match ty {
        Type::DiplomatOption(_) => true,
        Type::Opaque(op) => op.is_optional(),
        _ => false,
    }
}

/// Index of the first optional parameter that may default to `None`.
///
/// Python does not allow a parameter with a default before one without, so
/// only the optional parameters that are not followed by a required one get
/// a default.
pub(super) fn first_none_default<T: PyParam>(params: &[T]) -> usize {
    let has_default = |p: &&T| p.has_default_value() || p.is_optional();
    let defaulted = params.iter().rev().take_while(has_default).count();
    params.len() - defaulted
}

/// An enum variant's name plus its (optional, pre-escaped) docstring.
pub(super) struct EnumVariantInfo<'a> {
    pub(super) name: Cow<'a, str>,
    pub(super) docstring: Option<String>,
}

/// Context for generating a particular type's impl
/// 'tcx refers to the lifetime of the typecontext
/// 'cx refers to the lifetime of the context itself
pub(super) struct ItemGenContext<'cx, 'tcx> {
    pub formatter: &'cx PyFormatter<'tcx>,
    pub errors: &'cx ErrorStore<'tcx, String>,
    pub cpp: CppItemGenContext<'cx, 'tcx, 'cx>,
    pub config: &'cx Config,
    pub root_module: &'cx mut RootModule<'tcx>,
    pub submodules: &'cx mut BTreeMap<Cow<'tcx, str>, BTreeSet<Cow<'tcx, str>>>,
    /// Are we currently generating struct fields?
    pub generating_struct_fields: bool,
}

impl<'ccx, 'tcx: 'ccx> ItemGenContext<'ccx, 'tcx> {
    /// Checks for & adds modules with their parents to the root module definition.
    pub fn gen_modules(&mut self, id: SymbolId, _docstring: Option<&str>) {
        let namespaces = self.formatter.fmt_namespaces(id);

        let mut parent = self.root_module.module_name.clone();
        for module in namespaces {
            println!("Adding {module} to parent {parent}");
            self.submodules
                .entry(parent)
                .or_default()
                .insert(module.into());
            parent = module.into();
        }
    }

    fn init_extra_code_from_attrs(
        &self,
        custom_extra_code: &HashMap<IncludeLocation, IncludeSource>,
    ) -> ExtraCode {
        let extra_init_code =
            if let Some(s) = custom_extra_code.get(&IncludeLocation::InitializationBlock) {
                read_custom_binding(s, self.config, self.errors).unwrap_or_default()
            } else {
                Default::default()
            };

        let pre_extra_init_code =
            if let Some(s) = custom_extra_code.get(&IncludeLocation::PreInitializationBlock) {
                read_custom_binding(s, self.config, self.errors).unwrap_or_default()
            } else {
                Default::default()
            };

        ExtraCode {
            pre: pre_extra_init_code,
            post: Default::default(),
            inner: extra_init_code,
        }
    }

    /// Adds an enum definition to the current implementation.
    ///
    /// The enum is defined in C++ using a `class` with a single private field that is the
    /// C enum type. This enables us to add methods to the enum and generally make the enum
    /// behave more like an upgraded C++ type. We don't use `enum class` because methods
    /// cannot be added to it.
    pub fn gen_enum_def(
        &mut self,
        ty: &'tcx hir::EnumDef,
        id: TypeId,
        out: &mut dyn std::fmt::Write,
        binding_prefix: &mut dyn std::fmt::Write,
    ) {
        let type_name = self.formatter.cxx.fmt_type_name(id);
        let type_name_unnamespaced = self.formatter.cxx.fmt_type_name_unnamespaced(id);

        let values = ty
            .variants
            .iter()
            .map(|e| EnumVariantInfo {
                name: self.formatter.cxx.fmt_enum_variant(e),
                docstring: self.formatter.fmt_doc_literal(&e.docs, &e.attrs),
            })
            .collect::<Vec<_>>();

        let extra_init_code = self.init_extra_code_from_attrs(&ty.attrs.custom_extra_code);

        #[derive(Template)]
        #[template(path = "nanobind/enum_impl.cpp.jinja", escape = "none")]
        struct ImplTemplate<'a> {
            type_name: &'a str,
            values: Vec<EnumVariantInfo<'a>>,
            type_name_unnamespaced: &'a str,
            extra_init_code: ExtraCode,
            docs: Option<String>,
            is_sliceable: bool,
        }

        if ty.attrs.abi_compatible {
            write!(binding_prefix, "NB_MAKE_OPAQUE(std::vector<{type_name}>)")
                .expect("Could not write to header.");
            if ty.special_method_presence.comparator {
                write!(binding_prefix, "\nnamespace nanobind::detail {{ template<> struct is_equality_comparable<{type_name}>{{static constexpr bool value = false;}}; }}").expect("Could not write to header");
            }
        }

        ImplTemplate {
            type_name: &type_name,
            values,
            type_name_unnamespaced: &type_name_unnamespaced,
            extra_init_code,
            docs: self.formatter.fmt_doc_literal(&ty.docs, &ty.attrs),
            is_sliceable: ty.attrs.abi_compatible,
        }
        .render_into(out)
        .unwrap();

        self.add_to_root_module(id.into());
    }

    pub fn add_to_root_module(&mut self, id: SymbolId) {
        self.gen_modules(id, None);
        Self::gen_binding_fn(
            self.root_module,
            self.formatter.fmt_namespaces(id),
            self.formatter.fmt_binding_fn(id),
        );
    }

    pub fn gen_binding_fn(
        root_module: &mut RootModule,
        namespaces: impl Iterator<Item = &'tcx str>,
        binding_fn_name_unnamespaced: String,
    ) {
        let ns_vec = namespaces.collect::<Vec<_>>();
        let namespace_prefix = ns_vec.join("::");
        root_module
            .fwd_decls
            .entry(namespace_prefix.clone())
            .or_default()
            .push(format!("void {binding_fn_name_unnamespaced}(nb::module_);"));

        let module_namespaces = ns_vec.iter().map(|s| s.to_string()).collect();

        let entry = root_module.module_fns.entry(module_namespaces).or_default();

        let namespaced_binding_fn = [
            ns_vec.as_slice(),
            [binding_fn_name_unnamespaced.as_str()].as_slice(),
        ]
        .concat()
        .join("::");
        entry.push(namespaced_binding_fn);
    }

    pub fn gen_opaque_def(
        &mut self,
        ty: &'tcx hir::OpaqueDef,
        id: TypeId,
        out: &mut dyn std::fmt::Write,
    ) {
        let _guard = self.errors.set_context_ty((&ty.name).into());

        let type_name = self.formatter.cxx.fmt_type_name(id);
        let type_name_unnamespaced = self.formatter.cxx.fmt_type_name_unnamespaced(id);
        let methods = self.gen_all_method_infos(id, ty.methods.iter());

        let extra_init_code = self.init_extra_code_from_attrs(&ty.attrs.custom_extra_code);

        #[derive(Template)]
        #[template(path = "nanobind/opaque_impl.cpp.jinja", escape = "none")]
        struct ImplTemplate<'a> {
            type_name: &'a str,
            methods: &'a [MethodInfo<'a>],
            type_name_unnamespaced: &'a str,
            extra_init_code: ExtraCode,
            docs: Option<String>,
        }

        ImplTemplate {
            type_name: &type_name,
            methods: methods.as_slice(),
            type_name_unnamespaced: &type_name_unnamespaced,
            extra_init_code,
            docs: self.formatter.fmt_doc_literal(&ty.docs, &ty.attrs),
        }
        .render_into(out)
        .unwrap();
        self.add_to_root_module(id.into());
    }

    pub fn gen_struct_def<P: TyPosition>(
        &mut self,
        def: &'tcx hir::StructDef<P>,
        id: TypeId,
        out: &mut dyn std::fmt::Write,
        binding_prefix: &mut dyn std::fmt::Write,
    ) {
        let type_name = self.formatter.cxx.fmt_type_name(id);
        let type_name_unnamespaced = self.formatter.cxx.fmt_type_name_unnamespaced(id);

        self.generating_struct_fields = true;
        let field_decls = def
            .fields
            .iter()
            .map(|field| {
                self.gen_field_ty_decl(&field.ty, field.name.as_str(), &field.docs, &field.attrs)
            })
            .collect::<Vec<_>>();
        self.generating_struct_fields = false;

        let methods = self.gen_all_method_infos(id, def.methods.iter());

        self.gen_modules(id.into(), None);

        let extra_init_code = self.init_extra_code_from_attrs(&def.attrs.custom_extra_code);

        #[derive(Template)]
        #[template(path = "nanobind/struct_impl.cpp.jinja", escape = "none")]
        struct ImplTemplate<'a, P: hir::TyPosition> {
            type_name: &'a str,
            fields: &'a [NamedType<'a, P>],
            methods: &'a [MethodInfo<'a>],
            type_name_unnamespaced: &'a str,
            is_out: bool,
            has_constructor: bool,
            is_sliceable: bool,
            extra_init_code: ExtraCode,
            docs: Option<String>,
        }

        if def.attrs.abi_compatible {
            write!(binding_prefix, "NB_MAKE_OPAQUE(std::vector<{type_name}>)")
                .expect("Could not write to header.");
            if def.special_method_presence.comparator {
                // Bound vectors of types that return `std::optional<bool>` doesn't work for GCC. See https://github.com/rust-diplomat/diplomat/issues/1148
                // TODO: At some point we should just re-write the vector binding ourselves instead of having to sidestep this.
                write!(binding_prefix, "\nnamespace nanobind::detail {{ template<> struct is_equality_comparable<{type_name}>{{static constexpr bool value = false;}}; }}").expect("Could not write to header");
            }
        }

        ImplTemplate {
            type_name: &type_name,
            fields: field_decls.as_slice(),
            methods: methods.as_slice(),
            type_name_unnamespaced: &type_name_unnamespaced,
            has_constructor: methods.iter().any(|v| {
                matches!(
                    v.method.attrs.special_method,
                    Some(hir::SpecialMethod::Constructor)
                )
            }),
            is_out: matches!(id, TypeId::OutStruct(..)),
            is_sliceable: def.attrs.abi_compatible,
            extra_init_code,
            docs: self.formatter.fmt_doc_literal(&def.docs, &def.attrs),
        }
        .render_into(out)
        .unwrap();
        self.add_to_root_module(id.into());
    }

    pub fn gen_trait_def(
        &mut self,
        def: &'tcx TraitDef,
        id: TraitId,
        out: &mut dyn std::fmt::Write,
    ) {
        struct TraitMethodInfo<'a> {
            name: Cow<'a, str>,
            return_type_name: Cow<'a, str>,
            python_return_name: Cow<'a, str>,
            python_params: Vec<(Cow<'a, str>, Cow<'a, str>)>,
            params: Vec<NamedType<'a, hir::OutputOnly>>,

            /// What to return if the trait fails a cast.
            ffi_failed_return: String,
            docs: Option<String>,
        }

        #[derive(Template)]
        #[template(path = "nanobind/trait_impl.cpp.jinja", escape = "none")]
        struct ImplTemplate<'a> {
            trait_name: Cow<'a, str>,
            trait_name_unnamespaced: Cow<'a, str>,
            methods: &'a [TraitMethodInfo<'a>],

            docs: Option<String>,
        }

        let trait_name = self.formatter.cxx.fmt_symbol_name(id.into());
        let trait_name_unnamespaced = self.formatter.cxx.fmt_trait_name_unnamespaced(id);

        let methods = def.methods.iter().map(|m| {

            let ffi_failed_return = match m.output.as_ref() {
                hir::ReturnType::Fallible(_, Some(err)) => match err {
                    Type::Enum(e) => {
                        let ffi_error_name = e.resolve(self.cpp.c.tcx).variants.iter().find(|v| v.attrs.ffi_error);
                        if let Some(f) = ffi_error_name {
                            let enum_name = self.cpp.formatter.fmt_type_name(e.tcx_id.into());
                            let variant_name = self.cpp.formatter.fmt_enum_variant(f);
                            format!("{enum_name}({enum_name}::Value::{variant_name})")
                        } else {
                            unreachable!("Enum variant with FFI error not found (this should have been caught by the HIR)");
                        }
                    }
                    _ => unreachable!("Unsupported fallible type: {err:?} (this should have been caught by the HIR)"),
                }
                hir::ReturnType::Infallible(hir::SuccessType::Unit) => "".into(),
                _ => unreachable!("Unsupported trait return type {:?} (this should have been caught by the HIR)", m.output)
            };
            TraitMethodInfo {
                name: m.name.as_ref().expect("Could not get trait method name").as_str().into(),
                return_type_name: self.cpp.gen_cpp_return_type_name(&m.output, false),
                python_return_name: self.formatter.return_type_to_python_type(&m.output),
                python_params: m.params.iter().map(|p| {
                    (p.name.as_ref().expect("Could not get name").as_str().into(), self.formatter.hir_type_to_python_type(&p.ty))
                }).collect(),
                params: m.params.iter().map(|p| {
                    NamedType {
                        name: p.name.as_ref().expect("Could not get trait param name").as_str().into(),
                        type_name: self.cpp.gen_type_name(&p.ty),
                        ty: &p.ty,
                        default_value: None,
                        docstring: None
                    }
                }).collect::<Vec<_>>(),
                ffi_failed_return,
                docs: self.formatter.fmt_doc_literal(&def.docs, &def.attrs),
            }
        }).collect::<Vec<_>>();

        ImplTemplate {
            trait_name,
            trait_name_unnamespaced,
            methods: methods.as_slice(),

            docs: self.formatter.fmt_doc_literal(&def.docs, &def.attrs),
        }
        .render_into(out)
        .unwrap();

        self.add_to_root_module(id.into());
    }

    fn gen_all_method_infos(
        &mut self,
        id: TypeId,
        methods: std::slice::Iter<'tcx, hir::Method>,
    ) -> Vec<MethodInfo<'ccx>> {
        // BTree map ensures that the output will be sorted by method name for more consistent codegen output.
        let mut method_infos = BTreeMap::<String, MethodInfo>::new();

        for method in methods {
            if let Some(info) = self.gen_method_info(id.into(), method) {
                let key = info
                    .prop_name
                    .clone()
                    .unwrap_or(match method.attrs.special_method {
                        Some(hir::SpecialMethod::Constructor) => "__new__".into(),
                        _ => info.method_name.clone(),
                    });
                method_infos
                    // Use the property name as the key if present so we can collapse getters & setters
                    .entry(key.to_string())
                    .and_modify(|e| {
                        // If the entry already exists...
                        match method.attrs.special_method {
                            Some(hir::SpecialMethod::Getter(_)) => {
                                assert!(
                                    matches!(e.method.attrs.special_method, Some(hir::SpecialMethod::Setter(_))),
                                    "Method Info entry for {} already exists, but isn't a setter.",
                                    e.method_name
                                );
                                // If the entry previously associated with this was the setter,
                                // overwrite the method reference & method name with this getter
                                e.method = method;
                                e.method_name = info.method_name.clone();
                                e.cpp_method_name = info.cpp_method_name.clone();
                                e.docstring = info.docstring.clone();
                            }
                            Some(hir::SpecialMethod::Setter(_)) => {
                                assert!(
                                    matches!(
                                        e.method.attrs.special_method,
                                        Some(hir::SpecialMethod::Getter(_))
                                    ),
                                    "Method Info entry for {} already exists, but isn't a getter.",
                                    e.method_name
                                );
                                e.setter_name = Some(info.method_name.clone());
                                e.def = info.def.clone(); // when a setter exists, use it's qualifiers instead.
                                e.param_decls = info.param_decls.clone(); // also it's params, since the getter has none by definition.
                            }
                            None | Some(hir::SpecialMethod::Constructor | hir::SpecialMethod::NamedConstructor(_)) => {
                                if matches!(e.method.attrs.special_method, Some(hir::SpecialMethod::Constructor)) ^ matches!(method.attrs.special_method, Some(hir::SpecialMethod::Constructor)) {
                                    self.errors.push_error(format!("Methods {} and {} need to both be constructors to be overloaded properly.", e.method_name, info.method_name));
                                }

                                if matches!(e.method.attrs.special_method, Some(hir::SpecialMethod::Constructor)) {
                                    // Nanobind requires lower param definitions to be first when overriding new_:
                                    if info.param_decls.params.len() < e.param_decls.params.len() {
                                        let cpy = OverloadInfo {
                                            parameters: e.param_decls.clone(),
                                            method_name: Some(e.cpp_method_name.to_string()),
                                        };
                                        e.cpp_method_name = info.cpp_method_name.clone();
                                        e.param_decls = info.param_decls.clone();
                                        e.docstring = info.docstring.clone();
                                        e.overloads.push(cpy);
                                    } else {
                                        e.overloads.push(OverloadInfo { parameters: info.param_decls.clone(), method_name: Some(info.cpp_method_name.to_string()) });
                                    }
                                } else {
                                    e.overloads.push(OverloadInfo { parameters: info.param_decls.clone(), method_name: Some(info.cpp_method_name.to_string()) });
                                }
                            }
                            _ => { panic!("Method Info for {} already exists but isn't a getter or setter!", e.method_name); }
                        };
                    })
                    .or_insert(info);
            }
        }

        for info in method_infos.values() {
            if matches!(
                info.method.attrs.special_method,
                Some(hir::SpecialMethod::Setter(_))
            ) {
                self.errors.push_error(format!(
                    "Setter {} exists without a matching getter, which is not allowed by nanobind.",
                    info.method_name
                ));
            }
        }

        method_infos.into_values().collect()
    }

    /// Generates C++ code for referencing a particular type with a given name.
    fn gen_field_ty_decl<'a, P: TyPosition>(
        &mut self,
        ty: &'a Type<P>,
        var_name: &'a str,
        docs: &hir::Docs,
        attrs: &hir::Attrs,
    ) -> NamedType<'a, P>
    where
        'ccx: 'a,
    {
        let named_type_cpp = self.cpp.gen_field_ty_decl(true, ty, var_name);
        NamedType {
            name: named_type_cpp.var_name,
            type_name: named_type_cpp.type_name,
            ty,
            default_value: None,
            docstring: self.formatter.fmt_doc_literal(docs, attrs),
        }
    }

    pub(super) fn gen_method_info(
        &mut self,
        id: SymbolId,
        method: &'tcx hir::Method,
    ) -> Option<MethodInfo<'ccx>> {
        if method.attrs.disable {
            return None;
        }
        let _guard = self.errors.set_context_method((&method.name).into());
        let cpp_method_name = self.formatter.cxx.fmt_method_name(method);
        let method_name = self.formatter.fmt_method_name(method);

        if matches!(
            method.attrs.special_method,
            Some(hir::SpecialMethod::Indexer)
        ) {
            let is_fallible = if let hir::ReturnType::Infallible(hir::SuccessType::OutType(
                hir::Type::Opaque(op),
            )) = &method.output
            {
                op.is_optional()
            } else {
                matches!(
                    method.output,
                    hir::ReturnType::Fallible(..) | hir::ReturnType::Nullable(..)
                )
            };

            if !is_fallible {
                self.errors.push_error("In Nanobind, return type of indexers must be an Option or a Result. Python assumes all Diplomat indexers are sequences. See https://github.com/rust-diplomat/diplomat/issues/1128".into());
            }
        }

        let mut setter_name = None;

        let mut def_qualifiers = vec!["def"];

        let mut prop_name = None;
        if let Some(hir::SpecialMethod::Getter(name)) = &method.attrs.special_method {
            def_qualifiers.extend(["prop_ro"]);
            prop_name = Some(
                name.as_ref()
                    .map(|v| v.into())
                    .unwrap_or(method_name.clone()),
            );
        } else if let Some(hir::SpecialMethod::Setter(name)) = &method.attrs.special_method {
            def_qualifiers.extend(["prop_rw"]);
            setter_name = Some(method_name.clone());
            prop_name = Some(
                name.as_ref()
                    .map(|v| v.into())
                    .unwrap_or(method_name.clone()),
            );
        }

        if method.param_self.is_none()
            && !matches!(
                method.attrs.special_method,
                Some(hir::SpecialMethod::Constructor) // Constructors weirdly don't use def_static
            )
            && !matches!(id, hir::SymbolId::FunctionId(..))
        {
            def_qualifiers.extend(["static"]);
        }

        let mut has_op_cb = false;

        let param_decls = ParamInfo {
            params: method
                .params
                .iter()
                .map(|p| {
                    if let hir::Type::Callback(cb) = &p.ty {
                        has_op_cb |= cb.params.iter().any(|p| {
                            if let hir::Type::Opaque(op) = &p.ty {
                                !op.is_owned()
                            } else {
                                false
                            }
                        });
                    }
                    NamedType {
                        name: self.formatter.cxx.fmt_param_name(p.name.as_str()),
                        type_name: self.cpp.gen_type_name(&p.ty),
                        ty: &p.ty,
                        default_value: p.attrs.default_value.clone(),
                        docstring: None,
                    }
                })
                .collect(),
        };

        let mut visitor = method.borrowing_param_visitor(self.cpp.c.tcx, false);

        // Collect all the relevant borrowed params, with self in position 1 if present
        let mut param_borrows = Vec::new();

        let self_borrow = method
            .param_self
            .as_ref()
            .map(|s| visitor.visit_param(&s.ty.clone().into(), "self"));

        if let Some(b) = self_borrow.as_ref() {
            param_borrows.push(b.clone());
        };

        // Must be a separate call *after* collect to avoid double-borrowing visitor
        param_borrows.extend(
            method
                .params
                .iter()
                .map(|p| visitor.visit_param(&p.ty, p.name.as_str())),
        );

        let self_number = if matches!(
            method.attrs.special_method,
            Some(hir::SpecialMethod::Constructor)
        ) {
            1 // per the docs, constructors don't have "returns", they act on "self"
        } else {
            0
        };

        let mut lifetime_args = vec![];

        // Only returned values that are either created on return or return addresses previously unknown
        // to nanobind require additional annotation with keep_alive per: https://nanobind.readthedocs.io/en/latest/api_core.html#_CPPv4N8nanobind9rv_policyE
        // For any return of a reference to an existing object, nanobind is smart enough to locate its python wrapper object & correctly increment its refcount
        // No keep_alive for even borrowed string outputs, the type conversion always involves a copy
        if matches!(
            method.attrs.special_method,
            Some(hir::SpecialMethod::Iterator)
        ) || matches!(
            method.output.success_type(),
            hir::SuccessType::OutType(hir::OutType::Struct(..))
        ) || matches!(method.output.success_type(), hir::SuccessType::OutType(hir::OutType::Opaque(pth)) if pth.is_owned())
        {
            lifetime_args.extend(
                param_borrows
                    .into_iter()
                    .enumerate()
                    .filter_map(|(i, p)| match p {
                        hir::borrowing_param::ParamBorrowInfo::BorrowedSlice
                        | hir::borrowing_param::ParamBorrowInfo::Struct(_)
                        | hir::borrowing_param::ParamBorrowInfo::BorrowedOpaque => {
                            Some(format!(
                                "nb::keep_alive<{self_number}, {}>()",
                                i + 1 + self_number
                            )) // Keep 0 (the return) alive until the element at P is returned
                        }
                        _ => None,
                    })
                    .collect::<Vec<_>>(),
            );
        }

        // Keep this just in case our method is returning some initially unknown value to an Opaque.
        // This won't make a difference for methods that return a reference to an already created value.
        if matches!(method.output.success_type(), hir::SuccessType::OutType(hir::Type::Opaque(path)) if !path.is_owned())
            || matches!(&method.output, hir::ReturnType::Fallible(.., Some(hir::Type::Opaque(path))) if !path.is_owned())
        {
            // For any type -> `Type<'a>`, as long as our self reference `&'a self` has the same lifetime (`'a`), we can assume that `&'a`` self has some kind of ownership of the returned type.
            //  Because `rv_policy` is only applied to unknown types (i.e., newly created references), then we can apply `reference_internal` to any of the cases above, without worrying about unnecessarily increasing the reference count for when we return `self` (since `self` is an already known type to Nanobind).
            let str = match self_borrow.as_ref() {
                // For non-borrowed &self however, we can just return a standard reference that has no attachment to &self:
                Some(hir::borrowing_param::ParamBorrowInfo::NotBorrowed) | None => {
                    "nb::rv_policy::reference"
                }
                _ => "nb::rv_policy::reference_internal",
            };
            lifetime_args.push(str.to_owned());
        }

        Some(MethodInfo {
            method,
            method_name,
            cpp_method_name,
            def: def_qualifiers.join("_"),
            setter_name,
            prop_name,
            param_decls,
            lifetime_args: if lifetime_args.is_empty() {
                None
            } else {
                Some(lifetime_args.join(", ").into())
            },
            overloads: vec![],
            docstring: self.formatter.fmt_doc_literal(&method.docs, &method.attrs),
            has_op_cb,
        })
    }
}
