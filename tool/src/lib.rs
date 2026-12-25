// Enable once https://github.com/rust-lang/rust/issues/89554 is stable
// #![deny(non_exhaustive_omitted_patterns)] // diplomat_core uses non_exhaustive a lot; we should never miss its patterns

pub mod config;
pub mod versioned_env;
// Custom askama filters
pub(crate) mod filters;

// Backends
pub mod c;
mod cpp;
mod dart;
mod demo_gen;
mod dotnet;
mod js;
mod kotlin;
mod nanobind;
mod rust;

use colored::*;
use config::toml_value_from_str;
use config::{find_top_level_attr, Config};
use core::mem;
use core::panic;
use diplomat_core::ast::{write_report, ModuleIncludeInfo};
use diplomat_core::hir;
use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt;
use std::path::Path;

pub use hir::DocsUrlGenerator;

use crate::versioned_env::{DIPLOMAT_VERSION, VersionedEnv};

pub fn get_supported(target_language: &str) -> hir::BackendAttrSupport {
    match target_language {
        "c" => c::attr_support(),
        "cpp" => cpp::attr_support(),
        "dart" => dart::attr_support(),
        "js" => js::attr_support(),
        "demo_gen" => demo_gen::attr_support(),
        "kotlin" => kotlin::attr_support(),
        "dotnet" => dotnet::attr_support(),
        "py-nanobind" | "nanobind" => nanobind::attr_support(),
        "rust" => rust::attr_support(),
        o => panic!("Unknown target: {}", o),
    }
}

pub fn gen_env(entry : &Path, config : config::SharedConfig, out : &Path, pretty : bool) -> std::io::Result<()> {
    if !entry.exists() {
        eprintln!(
            "{}{}\n{}",
            "Error: ".red().bold(),
            if entry.file_name().map(|e| e == "lib.rs").unwrap_or_default() {
                "Could not find the lib.rs file to process."
            } else {
                "The entry file does not exist."
            },
            format!("{}", std::env::current_dir().unwrap().join(entry).display()).red()
        );
        std::process::exit(1);
    }

    let module = syn_inline_mod::parse_and_inline_modules(entry);

    // Canonicalize all import paths so that anyone attempting to import this file has the exact location.
    let entry_parent = std::fs::canonicalize(entry.parent().unwrap())?;
    
    let manifest_path = std::fs::canonicalize(config
        .manifest_dir
        .as_ref()
        .map(std::path::Path::new)
        .unwrap_or(
            entry_parent
                .parent()
                .expect("Could not get parent folder of entry file."),
        ))?;

    let cache = Some(&RefCell::new(HashMap::new()));

    // FIXME: Include info, better error messages
    let file = diplomat_core::ast::File::from_syn(&module, Some(ModuleIncludeInfo::new(&manifest_path, cache)), &diplomat_core::ast::SpanLocation::FilePath(entry_parent.to_string_lossy().into()));

    let out_env = VersionedEnv::new(file.all_types());
    let out_types = if pretty {
        ron::ser::to_string_pretty(&out_env, ron::ser::PrettyConfig::default()).expect("Could not serialize")
    } else {
        ron::to_string(&out_env).expect("Could not serialize")
    };

    std::fs::write(out, out_types)?;
    Ok(())
}

pub fn gen(
    entry: &Path,
    target_language: &str,
    out_folder: &Path,
    docs_url_gen: &DocsUrlGenerator,
    mut config: Config,
    silent: bool,
) -> std::io::Result<()> {
    if !entry.exists() {
        eprintln!(
            "{}{}\n{}",
            "Error: ".red().bold(),
            if entry.file_name().map(|e| e == "lib.rs").unwrap_or_default() {
                "Could not find the lib.rs file to process."
            } else {
                "The entry file does not exist."
            },
            format!("{}", std::env::current_dir().unwrap().join(entry).display()).red()
        );
        std::process::exit(1);
    }

    let parent = entry.parent();
    if parent.is_none() {
        eprintln!(
            "{} {}",
            "Could not find parent of entry file:".red(),
            entry.to_string_lossy()
        );
        std::process::exit(1);
    }
    let entry_parent = parent.unwrap();

    // Set the default binding location:
    if config
        .shared_config
        .custom_extra_code_location
        .as_os_str()
        .is_empty()
    {
        config.shared_config.custom_extra_code_location = entry_parent.to_path_buf();
    }

    // The HIR backends used to be named "c2", "js2", etc
    let target_language = target_language.strip_suffix('2').unwrap_or(target_language);
    let mut attr_validator = hir::BasicAttributeValidator::new(target_language);
    attr_validator.support = get_supported(target_language);
    if matches!(target_language, "demo_gen") {
        // So renames and disables are carried across.
        attr_validator.other_backend_names = vec!["js".to_string()];
    }

    let module = syn_inline_mod::parse_and_inline_modules(entry);

    // Config:
    // Just search the top-level lib.rs for the Config attributes for now. We can re-configure this to use AST to search ALL modules if need be.
    let cfg = find_top_level_attr(module.items.as_slice());
    for attr in cfg {
        for kvp in attr.key_value_pairs {
            config.set(&kvp.key, toml_value_from_str(&kvp.value));
        }
    }

    let config = config.get_overridden(target_language);

    let import_map = config.shared_config.import_map.iter().map(|(crate_name, path)| {
        let import_entry = std::path::Path::new(path);
        if !import_entry.exists() {
            panic!("Could not find import env file: {import_entry:?}");
        }

        let read = std::fs::read_to_string(path).expect(&format!("Could not read import crate: {import_entry:?}"));
        
        let env : VersionedEnv = ron::from_str(&read).expect("Could not parse Env");
        if *env.version() != DIPLOMAT_VERSION {
            eprintln!("Version mismatch on import. Expected {DIPLOMAT_VERSION:?}, got {:?}", env.version());
            std::process::exit(1);
        }

        (crate_name.clone(), env.env)
    }).collect();

    let lowering_config = config.shared_config.lowering_config();

    attr_validator.features_enabled = config.shared_config.features_enabled.clone();
    attr_validator.semver_unstable_features = config.shared_config.semver_unstable_features.clone();

    let manifest_path = config
        .shared_config
        .manifest_dir
        .as_ref()
        .map(std::path::Path::new)
        .unwrap_or(
            entry_parent
                .parent()
                .expect("Could not get parent folder of entry file."),
        );

    let cache = Some(&RefCell::new(HashMap::new()));

    let tcx = hir::TypeContext::from_syn(
        &module,
        lowering_config,
        attr_validator,
        import_map,
        Some(ModuleIncludeInfo::new(manifest_path, cache)),
        &diplomat_core::ast::SpanLocation::FilePath(entry.to_string_lossy().into()),
    )
    .unwrap_or_else(|e| {
        for err in e {
            eprintln!("{err}");
        }
        std::process::exit(1);
    });

    let (files, errors) = match target_language {
        "c" => c::run(&tcx, &config, docs_url_gen),
        "cpp" => cpp::run(&tcx, &config, docs_url_gen),
        "dart" => dart::run(&tcx, docs_url_gen),
        "js" => js::run(&tcx, config, docs_url_gen),
        "dotnet" => dotnet::run(&tcx, &config, docs_url_gen),
        "py-nanobind" | "nanobind" => nanobind::run(&tcx, config, docs_url_gen),
        "demo_gen" => {
            // If we don't already have an import path set up, generate our own imports:
            if !(config.demo_gen_config.module_name.is_some()
                || config.demo_gen_config.relative_js_path.is_some())
            {
                gen(
                    entry,
                    "js",
                    &out_folder.join("js"),
                    docs_url_gen,
                    config.clone(),
                    silent,
                )?;
            }
            demo_gen::run(entry, &tcx, docs_url_gen, config.clone())
        }
        "kotlin" => kotlin::run(&tcx, config.clone(), docs_url_gen),
        "rust" => rust::run(&tcx, docs_url_gen),
        o => panic!("Unknown target: {}", o),
    };

    let errors = errors.take_all();
    if !errors.is_empty() {
        eprintln!("Found errors whilst generating {target_language}:");

        for error in errors {
            let location = error
                .0
                .method
                .as_ref()
                .or(error.0.ty.as_ref())
                .map(|s| s.span().cloned())
                .expect("Could not find location for error.");
            let report = diplomat_core::ast::AstReport::new(
                format!("In {}", error.0),
                location,
                error.1,
                vec![],
            );
            let b: Box<dyn std::io::Write> = Box::new(std::io::stderr());
            write_report(&report, b, diplomat_core::ast::PrettyPrint::Default)
                .expect("Could not write report.");
        }
        eprintln!("Not generating files due to errors");
        // Eventually this should use eyre or something
        std::process::exit(1);
    }

    if !silent {
        println!(
            "{}",
            format!("Generating {target_language} bindings:")
                .green()
                .bold()
        );
    }
    for (subpath, text) in files.take_files() {
        let out_path = out_folder.join(subpath);
        if !silent {
            println!("{}", format!("  {}", out_path.display()).dimmed());
        }
        std::fs::create_dir_all(out_path.parent().unwrap()).unwrap();
        std::fs::write(&out_path, text)?;
    }

    Ok(())
}

/// This type abstracts over files being written to.
#[derive(Default, Debug)]
pub struct FileMap {
    // The context types exist as a way to avoid passing around a billion different
    // parameters. However, passing them around as &mut self restricts the amount of
    // borrowing that can be done. We instead use a RefCell to guard the specifically mutable bits.
    files: RefCell<HashMap<String, String>>,
}

impl FileMap {
    pub fn take_files(self) -> HashMap<String, String> {
        mem::take(&mut *self.files.borrow_mut())
    }

    pub fn add_file(&self, name: String, contents: String) {
        if self.files.borrow().get(&name).is_some() {
            panic!("File map already contains {}", name)
        }
        self.files.borrow_mut().insert(name, contents);
    }
}

/// This type acts as a "store" for errors, which can be appended to.
/// Keeps track of the context in which an error was generated.
///
/// You can use [`set_context_ty()`] and [`set_context_method()`] to set the context
/// as a type or method. They will return scope guards that will automatically pop the stack
/// once they go out of scope, so you don't have to worry about errors originating from code
/// that does not set a context.
#[derive(Default)]
pub struct ErrorStore<'tcx, E> {
    /// The stack of contexts reached so far
    context: RefCell<Option<ErrorContext<'tcx>>>,
    errors: RefCell<Vec<(ErrorContext<'tcx>, E)>>,
}

impl<'tcx, E> ErrorStore<'tcx, E> {
    /// Set the context to a named type. Will return a scope guard that will automatically
    /// clear the context on drop.
    pub fn set_context_ty<'a>(
        &'a self,
        ty: Cow<'tcx, hir::LocIdent>,
    ) -> ErrorContextGuard<'a, 'tcx, E> {
        let new = ErrorContext {
            ty: Some(ty),
            method: None,
        };
        let old = (*self.context.borrow_mut()).replace(new);
        ErrorContextGuard(self, old)
    }

    /// Set the context to a named method. Will return a scope guard that will automatically
    /// clear the context on drop.
    pub fn set_context_method<'a>(
        &'a self,
        method: Cow<'tcx, hir::LocIdent>,
    ) -> ErrorContextGuard<'a, 'tcx, E> {
        let new = ErrorContext {
            ty: self.context.borrow().clone().and_then(|c| c.ty),
            method: Some(method),
        };

        let old = (*self.context.borrow_mut()).replace(new);
        ErrorContextGuard(self, old)
    }

    pub fn push_error(&self, error: E) {
        self.errors.borrow_mut().push((
            self.context
                .borrow()
                .clone()
                .expect("Cannot push error without context."),
            error,
        ));
    }

    pub fn take_all(&self) -> Vec<(ErrorContext<'tcx>, E)> {
        mem::take(&mut self.errors.borrow_mut())
    }
}

/// The context in which an error was discovered
#[derive(Clone, Default)]
pub struct ErrorContext<'tcx> {
    /// Type may not always be set (for free-standing functions)
    ty: Option<Cow<'tcx, hir::LocIdent>>,
    method: Option<Cow<'tcx, hir::LocIdent>>,
}

impl<'tcx> ErrorContext<'tcx> {
    pub fn ty(&self) -> Option<Cow<'tcx, hir::LocIdent>> {
        self.ty.clone()
    }

    pub fn method(&self) -> Option<Cow<'tcx, hir::LocIdent>> {
        self.method.clone()
    }
}

impl fmt::Display for ErrorContext<'_> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let ty_ident = if let Some(ty) = &self.ty {
            format!("{ty}")
        } else {
            "".into()
        };

        let method_ident = if let Some(method) = &self.method {
            format!("{method}")
        } else {
            "".into()
        };

        match (ty_ident.is_empty(), method_ident.is_empty()) {
            (false, true) => write!(f, "{ty_ident}"),
            (true, false) => write!(f, "{method_ident}"),
            (false, false) => write!(f, "{ty_ident}::{method_ident}"),
            (true, true) => write!(f, "<unknown location>"),
        }
    }
}

/// Scope guard terminating the context created `set_context_*` method on [`ErrorStore`]
#[must_use]
pub struct ErrorContextGuard<'a, 'tcx, E>(&'a ErrorStore<'tcx, E>, Option<ErrorContext<'tcx>>);

impl<E> Drop for ErrorContextGuard<'_, '_, E> {
    fn drop(&mut self) {
        let _ = mem::replace(&mut *self.0.context.borrow_mut(), mem::take(&mut self.1));
    }
}

pub(crate) fn read_custom_binding<'a, 'b>(
    source: &hir::IncludeSource,
    config: &Config,
    errors: &'b ErrorStore<'a, String>,
) -> Result<String, ()> {
    match source {
        hir::IncludeSource::File(path) => {
            let path = config.shared_config.custom_extra_code_location.join(path);
            std::fs::read_to_string(&path).map_err(|e| {
                errors.push_error(format!("Cannot find file {}: {e}", path.display()));
            })
        }
        hir::IncludeSource::Source(s) => Ok(s.clone()),
        _ => panic!("Unrecognized IncludeSource: {:?}", source),
    }
}
