mod formatter;
pub(crate) mod gen;
mod header;

use std::collections::BTreeMap;

pub use self::formatter::CFormatter;
pub(crate) use self::formatter::CAPI_NAMESPACE;
pub use self::gen::ItemGenContext;
pub(crate) use self::header::Header;

use crate::{ErrorStore, FileMap};
use diplomat_core::hir::BackendAttrSupport;
use diplomat_core::hir::{self, DocsUrlGenerator};

pub(crate) fn attr_support() -> BackendAttrSupport {
    let mut a = BackendAttrSupport::default();

    a.namespacing = false;
    a.memory_sharing = true;
    a.non_exhaustive_structs = false;
    a.method_overloading = false;
    a.utf8_strings = true;
    a.utf16_strings = true;
    a.static_slices = true;

    a.constructors = false;
    a.named_constructors = false;
    a.fallible_constructors = false;
    a.accessors = false;
    a.static_accessors = false;
    a.comparators = false;
    a.stringifiers = false;
    a.iterators = false;
    a.iterables = false;
    a.indexing = false;
    a.arithmetic = false;
    a.option = true;
    a.callbacks = true;
    a.traits = true;
    a.custom_errors = false;
    a.traits_are_send = false;
    a.traits_are_sync = false;
    a.generate_mocking_interface = false;
    a.abi_compatibles = true;
    a.struct_refs = true;
    a.mut_struct_refs = true;
    a.free_functions = true;
    a.mutable_slices = true;
    a.opaque_slices = true;
    a.generic_writeables = true;
    a.utf16_writeables = true;

    a.imports = true;

    a
}


#[derive(Default, Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct CConfig {
    /// A map of imports and where they're located relative to the exported bindings.
    /// 
    /// Will default to `#include "library_name/FILE"` otherwise.
    pub import_relative_paths : BTreeMap<String, String>,
}

impl CConfig {
    pub fn set(&mut self, key : &str, value : toml::Value) {
        match key {
            "import_relative_paths" => {
                self.import_relative_paths = value.as_table().map(|t| {
                    t.iter().map(|e| {
                        (e.0.clone(), e.1.as_str().expect("Could not match value to string").to_string())
                    }).collect()
                }).expect("Could not read import relative paths as table")
            }
            _ => panic!("Unrecognized C config key: {key}"),
        }
    }
}

#[derive(askama::Template)]
#[template(path = "c/runtime.h.jinja", escape = "none")]
pub struct Runtime;

pub(crate) fn run<'tcx>(
    tcx: &'tcx hir::TypeContext,
    config: &crate::Config,
    docs_url_gen: &'tcx DocsUrlGenerator,
) -> (FileMap, ErrorStore<'tcx, String>) {
    let files = FileMap::default();
    let formatter = CFormatter::new(tcx, false, config, docs_url_gen, config.c_config.import_relative_paths.clone());
    let errors = ErrorStore::default();

    files.add_file("diplomat_runtime.h".into(), Runtime.to_string());

    for (id, ty) in tcx.all_types() {
        if ty.attrs().disable {
            // Skip type if disabled
            continue;
        }

        let decl_header_path = formatter.fmt_decl_header_path(id.into());
        let impl_header_path = formatter.fmt_impl_header_path(id.into());

        let _guard = errors.set_context_ty(ty.name_with_span().into());
        let context = ItemGenContext {
            tcx,
            formatter: &formatter,
            errors: &errors,
            is_for_cpp: false,
            decl_header_path: &decl_header_path,
            impl_header_path: &impl_header_path,
        };

        let decl_header = match id {
            hir::TypeId::Enum(e) => context.gen_enum_def(e),
            hir::TypeId::Opaque(o) => context.gen_opaque_def(o),
            hir::TypeId::Struct(s) => context.gen_struct_def::<hir::Everywhere>(s),
            hir::TypeId::OutStruct(s) => context.gen_struct_def::<hir::OutputOnly>(s),
            _ => unreachable!("unknown AST/HIR variant"),
        };

        let impl_header = context.gen_impl(id);

        files.add_file(decl_header_path, decl_header.to_string());
        files.add_file(impl_header_path, impl_header.to_string());
    }

    for (id, trt) in tcx.all_traits() {
        if trt.attrs.disable {
            // Skip type if disabled
            continue;
        }

        let decl_header_path = formatter.fmt_decl_header_path(id.into());
        let impl_header_path = formatter.fmt_impl_header_path(id.into());

        let _guard = errors.set_context_ty((&trt.name).into());
        let context = ItemGenContext {
            tcx,
            formatter: &formatter,
            errors: &errors,
            is_for_cpp: false,
            decl_header_path: &decl_header_path,
            impl_header_path: &impl_header_path,
        };

        let (_, decl_header) = context.gen_trait_def(id);
        files.add_file(decl_header_path, decl_header.to_string());
    }
    // loop over traits too

    let impl_header_path = "free_functions.h".to_string();

    let context = ItemGenContext {
        tcx,
        formatter: &formatter,
        errors: &errors,
        is_for_cpp: false,
        decl_header_path: "",
        impl_header_path: &impl_header_path,
    };

    let impl_header = context.gen_function_impls(None, tcx.all_free_functions().map(|(_, m)| m));

    if !impl_header.body.is_empty() {
        files.add_file(impl_header.path.clone(), impl_header.to_string());
    }

    (files, errors)
}
