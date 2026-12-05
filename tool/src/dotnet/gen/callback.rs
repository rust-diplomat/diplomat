use askama::Template;

use super::DotnetPrimitives;

/// The C# glue for one `impl Fn` / `impl FnMut` parameter: the function Rust
/// calls, which finds the caller's delegate and runs it. Every callback
/// parameter gets its own, since each has its own signature.
///
/// With `callback_returns_must_be_fallible` enabled, every callback returns
/// `Result<T, E>` where `E` is an enum carrying a `#[diplomat::attr(*, ffi_error)]`
/// variant. Expected business errors throw `{E}Exception` -> `Err(ex.Inner)`;
/// any unexpected exception is stored on the callback's `DiplomatCallbackBox`
/// and returned as `Err(E.{ffi_error_variant})` instead of aborting the process.
#[derive(Template)]
#[template(path = "dotnet/callback.cs.jinja", escape = "none")]
pub(crate) struct DotnetCallback {
    pub(super) namespace: String,
    /// `Callback_{method ABI name}_{parameter}`, the name the C backend gives
    /// the same callback.
    pub(crate) name: String,
    /// The delegate the caller passes, such as `Func<int, int>` or `Action`.
    pub(super) delegate_type: String,
    /// `None` for `Result<(), E>`; `Some` for `Result<T, E>`.
    pub(super) ok: Option<CallbackValue>,
    /// Wire struct name, e.g. `DiplomatResultIntFFIError`.
    pub(super) raw_result_type: String,
    /// Generated exception class name, e.g. `FFIErrorException`.
    pub(super) exception_name: String,
    /// C# error enum name, e.g. `FFIError`.
    pub(super) error_enum_type: String,
    /// C# enum variant marked `ffi_error`, e.g. `FFI`.
    pub(super) ffi_error_variant: String,
    pub(super) params: Vec<DotnetCallbackParam>,
}

pub(crate) struct DotnetCallbackParam {
    /// The parameter as Rust passes it: `int arg0`, `Raw.Point arg1`, `Raw.MyString* arg0`.
    pub(super) raw_decl: String,
    /// The same value as the delegate takes it: `arg0`, `Point.FromFFI(arg1)`, `managedArg0`.
    pub(super) managed_expr: String,
    /// True when the native delegate / `Invoke` signature or conversion uses raw pointers.
    pub(super) needs_unsafe: bool,
    /// Present for borrowed opaque parameters (`&T` / `&mut T`), which must be
    /// invalidated in a `finally` block as soon as the callback returns.
    pub(super) scoped_borrow: Option<ScopedOpaqueBorrow>,
    /// Present for owned opaque parameters (`Box<T>` / `Option<Box<T>>`), which
    /// are wrapped into locals before any slice/string conversion so an
    /// exception in another parameter cannot leak Rust-owned memory.
    pub(super) owned_opaque: Option<OwnedOpaqueParam>,
}

pub(crate) struct OwnedOpaqueParam {
    pub(super) wrapper_type: String,
    pub(super) managed_var: String,
    pub(super) raw_var: String,
    pub(super) raw_name: String,
    pub(super) is_optional: bool,
}

pub(crate) struct ScopedOpaqueBorrow {
    pub(super) wrapper_type: String,
    pub(super) managed_var: String,
    pub(super) handle_var: String,
    pub(super) raw_name: String,
    pub(super) wrapper_kind: &'static str,
    pub(super) is_optional: bool,
}

#[derive(Clone)]
pub(crate) enum CallbackValue {
    Primitive(DotnetPrimitives),
    Enum(String),
    Struct(String),
}

impl CallbackValue {
    pub(super) fn managed_type(&self) -> String {
        match self {
            Self::Primitive(p) => p.to_string(),
            Self::Enum(name) | Self::Struct(name) => name.clone(),
        }
    }

    fn to_raw_expr(&self, expr: &str) -> String {
        match self {
            Self::Struct(_) => format!("{expr}.AsFFI()"),
            Self::Primitive(_) | Self::Enum(_) => expr.to_string(),
        }
    }
}

impl DotnetCallback {
    fn needs_unsafe(&self) -> bool {
        self.params.iter().any(|p| p.needs_unsafe)
    }

    fn scoped_borrows(&self) -> Vec<&ScopedOpaqueBorrow> {
        self.params
            .iter()
            .filter_map(|p| p.scoped_borrow.as_ref())
            .collect()
    }

    fn owned_opaques(&self) -> Vec<&OwnedOpaqueParam> {
        self.params
            .iter()
            .filter_map(|p| p.owned_opaque.as_ref())
            .collect()
    }

    fn raw_params(&self) -> String {
        self.params
            .iter()
            .map(|param| format!(", {}", param.raw_decl))
            .collect()
    }

    fn invoke_expr(&self) -> String {
        let managed_args: Vec<&str> = self
            .params
            .iter()
            .map(|p| p.managed_expr.as_str())
            .collect();
        format!(
            "(({})box.Callback)({})",
            self.delegate_type,
            managed_args.join(", ")
        )
    }

    fn call_lines(&self) -> Vec<String> {
        let call = self.invoke_expr();
        match &self.ok {
            None => vec![
                format!("{call};"),
                format!("return Raw.{}.FromOk();", self.raw_result_type),
            ],
            Some(v) => {
                let managed = v.managed_type();
                let raw_value = v.to_raw_expr("result");
                vec![
                    format!("{managed} result = {call};"),
                    format!("return Raw.{}.FromOk({raw_value});", self.raw_result_type),
                ]
            }
        }
    }
}
