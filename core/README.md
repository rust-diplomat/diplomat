# diplomat_core

Shared code for [Diplomat](https://github.com/rust-diplomat/diplomat), a tool for generating FFI definitions that let other languages call Rust code.

Most users do not need to depend on this crate directly. To expose a Rust library to other languages, use [`diplomat`](https://crates.io/crates/diplomat), [`diplomat-runtime`](https://crates.io/crates/diplomat-runtime) and [`diplomat-tool`](https://crates.io/crates/diplomat-tool) instead.

This crate is used by both the `#[diplomat::bridge]` macro and `diplomat-tool`. It contains:

- `ast`: the types Diplomat extracts from a `#[diplomat::bridge]` module.
- `hir`: a higher-level, validated representation of the same API, which the `diplomat-tool` backends use to generate bindings. It needs the `hir` feature.

The `pretty-print` feature renders errors as annotated source snippets, using [`annotate-snippets`](https://crates.io/crates/annotate-snippets).

If you want to work on Diplomat itself, see the [developer chapter of the book](https://rust-diplomat.github.io/diplomat/developer.html).
