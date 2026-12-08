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
    /// True when any parameter uses `DiplomatUtf8Span` (validated `&str`),
    /// gating emission of `DiplomatUtf8Span.cs`.
    pub(crate) uses_utf8_span: bool,
    /// `None` for `Result<(), E>`; `Some` for `Result<T, E>`.
    pub(super) ok: Option<CallbackValue>,
    /// Wire struct name, e.g. `DiplomatResultIntFFIError`.
    pub(super) raw_result_type: String,
    /// Generated exception class name, e.g. `FFIErrorException`.
    pub(super) exception_name: String,
    /// C# error enum name, e.g. `FFIError`.
    pub(super) error_enum_type: String,
    /// Valid C# enum variant expressions for the error enum, e.g. `FFIError.Ffi`.
    pub(super) error_enum_valid_variants: Vec<String>,
    /// C# enum variant marked `ffi_error`, e.g. `Ffi`.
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
    /// Present for owned opaque parameters (`Box<T>` / `Option<Box<T>>`), which
    /// are wrapped into locals before any other conversion so an exception in
    /// another parameter cannot leak Rust-owned memory.
    pub(super) owned_opaque: Option<OwnedOpaqueParam>,
}

pub(crate) struct OwnedOpaqueParam {
    pub(super) wrapper_type: String,
    pub(super) managed_var: String,
    pub(super) raw_var: String,
    pub(super) raw_name: String,
    pub(super) is_optional: bool,
}

#[derive(Clone)]
pub(crate) struct CallbackEnumFieldCheck {
    pub(super) field_name: String,
    pub(super) enum_name: String,
    pub(super) valid_variants: Vec<String>,
}

#[derive(Clone)]
pub(crate) enum CallbackValue {
    Primitive(DotnetPrimitives),
    Enum {
        name: String,
        valid_variants: Vec<String>,
    },
    Struct {
        name: String,
        enum_field_checks: Vec<CallbackEnumFieldCheck>,
    },
}

pub(crate) fn enum_valid_expr(expr: &str, valid_variants: &[String]) -> String {
    if valid_variants.is_empty() {
        "false".to_string()
    } else {
        format!("{expr} is {}", valid_variants.join(" or "))
    }
}

impl CallbackValue {
    pub(super) fn managed_type(&self) -> String {
        match self {
            Self::Primitive(p) => p.to_string(),
            Self::Enum { name, .. } | Self::Struct { name, .. } => name.clone(),
        }
    }

    fn to_raw_expr(&self, expr: &str) -> String {
        match self {
            Self::Struct { .. } => format!("{expr}.AsFFI()"),
            Self::Primitive(_) | Self::Enum { .. } => expr.to_string(),
        }
    }
}

impl DotnetCallback {
    fn needs_unsafe(&self) -> bool {
        self.params.iter().any(|p| p.needs_unsafe)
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

    fn error_enum_valid_expr(&self, expr: &str) -> String {
        enum_valid_expr(expr, &self.error_enum_valid_variants)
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
                let mut lines = vec![format!("{managed} result = {call};")];
                match v {
                    CallbackValue::Primitive(_) => {}
                    CallbackValue::Enum {
                        name,
                        valid_variants,
                    } => {
                        if valid_variants.is_empty() {
                            lines.push(format!(
                                "throw new ArgumentOutOfRangeException(\"result\", result, \"Invalid {name} enum value.\");"
                            ));
                            return lines;
                        }
                        let valid = enum_valid_expr("result", valid_variants);
                        lines.push(format!(
                            "if (!({valid})) {{ throw new ArgumentOutOfRangeException(\"result\", result, \"Invalid {name} enum value.\"); }}"
                        ));
                    }
                    CallbackValue::Struct {
                        enum_field_checks, ..
                    } => {
                        for check in enum_field_checks {
                            let expr = format!("result.{}", check.field_name);
                            if check.valid_variants.is_empty() {
                                lines.push(format!(
                                    "throw new ArgumentOutOfRangeException(\"{}\", {expr}, \"Invalid {} enum value.\");",
                                    check.field_name, check.enum_name
                                ));
                                return lines;
                            }
                            let valid = enum_valid_expr(&expr, &check.valid_variants);
                            lines.push(format!(
                                "if (!({valid})) {{ throw new ArgumentOutOfRangeException(\"{}\", {expr}, \"Invalid {} enum value.\"); }}",
                                check.field_name, check.enum_name
                            ));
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
