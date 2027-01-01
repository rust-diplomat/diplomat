# diplomat

The macro crate of [Diplomat](https://github.com/rust-diplomat/diplomat), a tool for generating FFI definitions that let other languages call Rust code.

This crate provides the `#[diplomat::bridge]` macro. Put it on a module to choose the types and methods you want to expose. The macro generates the `extern "C"` layer for them, and [`diplomat-tool`](https://crates.io/crates/diplomat-tool) generates matching bindings for C, C++, JavaScript/TypeScript, Dart, .NET, Kotlin and Python.

## Usage

Add this crate together with [`diplomat-runtime`](https://crates.io/crates/diplomat-runtime), which the generated code relies on:

```shell
cargo add diplomat diplomat-runtime
```

Then write a bridge module:

```rust
#[diplomat::bridge]
mod ffi {
    #[diplomat::opaque]
    pub struct Counter(u32);

    impl Counter {
        pub fn new(start: u32) -> Box<Counter> {
            Box::new(Counter(start))
        }

        pub fn get(&self) -> u32 {
            self.0
        }
    }
}
```

and generate bindings for it, for example for C++:

```shell
cargo install diplomat-tool
diplomat-tool cpp cpp/
```

See [the book](https://rust-diplomat.github.io/diplomat/) for the supported types, attributes and backends.
