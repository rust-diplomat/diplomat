# diplomat-tool

The command line tool of [Diplomat](https://github.com/rust-diplomat/diplomat), a tool for generating FFI definitions that let other languages call Rust code.

It reads the `#[diplomat::bridge]` modules of a Rust crate, written with the [`diplomat`](https://crates.io/crates/diplomat) macro, and generates bindings for them in another language.

## Usage

```shell
cargo install diplomat-tool
diplomat-tool <target language> <output folder>
```

Run it in the root of the crate. It starts at `src/lib.rs` unless you pass another path with `--entry`, and reads settings from `config.toml` if there is one.

The target languages are:

| Target | Bindings |
| --- | --- |
| `c` | C |
| `cpp` | C++ |
| `dart` | Dart |
| `js` | JavaScript/TypeScript, using WebAssembly |
| `demo_gen` | Web demos of your library, on top of the `js` bindings |
| `dotnet` | .NET (C#) |
| `kotlin` | Kotlin, using JNA |
| `nanobind` | Python, using [nanobind](https://nanobind.readthedocs.io/en/latest/index.html) |
| `rust` | Rust (experimental) |

Some targets need settings, such as the library name or a Kotlin package domain. Put them in `config.toml` or pass them with `--config`, for example `--config lib_name=somelib`.

Run `diplomat-tool --help` for all options. [The book](https://rust-diplomat.github.io/diplomat/) covers the macro, the supported types and the [settings](https://rust-diplomat.github.io/diplomat/config.html).
