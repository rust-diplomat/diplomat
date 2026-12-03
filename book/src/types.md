# Types

Diplomat only supports a small set of types that can be passed over FFI.

 - Builtins:
     - All integers
     - `bool`
     - `char`
     - `DiplomatChar` (`u32`), which is treated as `char`-equivalent on the backend language, but need not be a valid Unicode code point for the Rust code to be sound.
     - [Slices](./types/slices.md), `&[T]` where `T` is one of:
         - An integer type
         - `bool`
         - `char`
         - `DiplomatByte` (`u8`): The same as `u8` except in languages where "byte buffer" and "list of integers" are different types
         - `Box<OpaqueType>`
         - [`OpaqueType`](./types/slices.md#opaques)
         - [`PrimitiveStruct`](./types/slices.md#primitive-structs)
         - `DiplomatUnvalidatedUtf8Slice`: An array of unvalidated strings, expected to be UTF-8. Currently only supported in C/C++ backends
     - [String slices](./types/slices.md#strings-utf8_strings-and-utf16_strings):
         - `&str`: A validated, UTF-8 string. Will be converted/validated by the target language bindings if necessary.
         - `&DiplomatUnvalidatedUtf8`: An unvalidated string expected to be UTF-8.
         - `&DiplomatUnvalidatedUtf16`: An unvalidated string expected to be UTF-16.
     - [`DiplomatWrite`, `DiplomatWrite16`, and `DiplomatWriteGeneric<T>`](./types/write.md) for returning UTF-8 strings, UTF-16 strings, or primitive buffers. This needs to be the last parameter of the method.
     - [`Option<&T>` ,`Option<Box<T>>`](./types/option.md) of opaque types, `Option<T>` of structs, enums, primitives, or the above slice types
     - [Callbacks](./types/callbacks.md) in parameters. Support is limited.
     - [`Result<T, E>`](./types/result.md) in return values
     - `()` as a `Result` `Ok`/`Error` type, or as a return value
 - Custom types
     - Custom [opaque types](./types/opaque.md) (passed as references or via `Box<T>`)
     - Custom [structs and C-like enums](./types/structs.md)
     - Custom [traits](./types/traits.md)

More types can be supported in the future.

The _main_ distinction to keep track of is between "opaque types" and "structs": opaque types are for when you want to wrap a Rust object that has its own semantics, whereas "structs" are for when you want to transparently pass around multiple values at once (usually when you want to make an options struct as an argument, or return multiple values at once).
