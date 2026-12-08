use askama::Template;

use super::DotnetPrimitives;

/// The C# glue for one `impl Fn` / `impl FnMut` parameter: the function Rust
/// calls, which finds the caller's delegate and runs it. Every callback
/// parameter gets its own, since each has its own signature.
#[derive(Template)]
#[template(path = "dotnet/callback.cs.jinja", escape = "none")]
pub(crate) struct DotnetCallback {
    pub(super) namespace: String,
    /// `Callback_{method ABI name}_{parameter}`, the name the C backend gives
    /// the same callback.
    pub(crate) name: String,
    /// The delegate the caller passes, such as `Func<int, int>`.
    pub(super) delegate_type: String,
    /// True when the trampoline wraps a raw pointer in a span.
    pub(super) needs_unsafe: bool,
    /// True when any parameter uses `DiplomatUtf8Span` (validated `&str`),
    /// gating emission of `DiplomatUtf8Span.cs`.
    pub(crate) uses_utf8_span: bool,
    /// `None` when the callback returns nothing.
    pub(super) ok: Option<CallbackValue>,
    pub(super) params: Vec<DotnetCallbackParam>,
}

pub(crate) struct DotnetCallbackParam {
    /// The parameter as Rust passes it: `int arg0`, `Raw.Point arg1`.
    pub(super) raw_decl: String,
    /// The same value as the delegate takes it: `arg0`, `Point.FromFFI(arg1)`.
    pub(super) managed_expr: String,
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

    fn raw_type(&self) -> String {
        match self {
            Self::Struct(name) => format!("Raw.{name}"),
            Self::Primitive(_) | Self::Enum(_) => self.managed_type(),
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
    fn raw_return_type(&self) -> String {
        match &self.ok {
            Some(value) => value.raw_type(),
            None => "void".to_string(),
        }
    }

    fn returns_bool(&self) -> bool {
        matches!(&self.ok, Some(CallbackValue::Primitive(p)) if p.is_bool())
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
            "(({})GCHandle.FromIntPtr(data).Target!)({})",
            self.delegate_type,
            managed_args.join(", ")
        )
    }

    fn call_statement(&self) -> String {
        let call = self.invoke_expr();
        match &self.ok {
            None => format!("{call};"),
            Some(value) => format!("return {};", value.to_raw_expr(&call)),
        }
    }
}
