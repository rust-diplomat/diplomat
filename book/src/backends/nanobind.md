# Nanobind Backend

## Type Conversion
The Nanobind backend is backed by the [C++ backend](./cpp.md#type-conversion) (through [Nanobind](https://nanobind.readthedocs.io/en/latest/)), so a lot of type conversions are handled through Nanobind's discretion, with some exceptions.

### Primitives
| Rust Type |   Python Type   |
|-----------|------------|
|    u8     |   int  |
|    u16    |  int  |
|    u32    |  int  |
|    u64    |  int  |
|    u128   | unsupported|
|    i8     |    int  |
|    i16    |    int |
|    i32    |    int |
|    i64    |    int |
|    i128   | unsupported|
|   bool    |   bool     |
|   char    |   str |
|   isize   |   int |
|   usize   |   int   |
|    f32    |    float   |
|    f64    |    float  |

### Struct Types
|    Diplomat Type                       |       Python Type      |
|----------------------------------------|-------------------|
|  `#[diplomat::opaque] pub struct Type` | `class Type`    |
|           `pub struct Type`            | `class Type`|
|           `pub enum Type`              | `class Type`       |

#### Opaques
These are Python classes bound to C++ through Nanobind.

#### Structs
These are Python classes, bound similarly to opaques; however, each field is defined as properties on the class.

Note that Nanobind treats structures in Python as classes that hold mutable references to an underlying C++ type. For this reason, Nanobind treats every struct as if it is a [mutable reference when generating C++ bindings](./cpp.md#mut-struct).
However, if you still wish to access these structs mutably within your own method bindings, you will still need to tag them with [`#[diplomat::attr(*, mut_struct_ref)]`](../attrs/references.md).

#### Enums
These are also bound as classes, but with an inner bound `enum.Enum` class. The variants can be accessed through the parent `Type.*`, but the inner enum type can be accessed through `Type.Type`. 

### Options
Any `Option<T>` type in Python is represented as a `T | None` value.

### Results
All `Result<T, E>` functions return `T`, and throw an `Exception` with `Exception.args` set to contain `E` converted into Python:

```py
try:
    somelib.FailingFunction()
except Exception as e:
    error_type = e.args[0]
```

### Slices
|    Diplomat Type                       |       Python Type      |
|----------------------------------------|-------------------|
|           `&[Primitive]`               |`List[Primitive]` or `ndarray((N,), dtype=Primitive)`|
|`&str` or `&DiplomatUnvalidatedUtf8` or `DiplomatUnvalidatedUtf8Slice` or `DiplomatValidUtf8Slice`|`str`|
|`&DiplomatUnvalidatedUtf16` or `DiplomatUnvalidatedUtf16Slice`|Unsupported|
|`&[&str] or &[DiplomatUnvalidatedUtf8Slice]` or `&[DiplomatValidUtf8Slice]`|`str`|
|`&[DiplomatUnvalidatedUtf16Slice]`|Unsupported|

Slices in the Nanobind backend are `List` types. Generally, lists are copied on the C++->Python boundary, except for [numpy types](#numpy) and [specialized slice types](#slices-copying-on-the-boundary).

#### NumPy
If you have `ndarray` support through `NumPy`, and the inner slice type is supported by `dlpack`, Diplomat will return an `ndarray` type. These are passed by reference, and are not copied over the C++->Python boundary. 

### DiplomatWrite
The Nanobind backend uses the [default C++ implementation for DiplomatWrite](./cpp.md#diplomatwrite), and so returns a `str` type.

### Callbacks
Implemented as any ordinary Python function (lambda or `def` will work). Callback returns are fallible, so any callback return must be bound with [ffi_error](#ffi-errors).

### Traits
Trait methods are fallible here, so any returned trait must be bound with [ffi_error](#ffi-errors).

Implemented as classes that subclass a given `TraitName`. Python will raise a `TypeError` if *any* method is not implemented in the trait. If you attempt to `super()` a trait name, since the method is abstract, it will raise a `TypeError`. Any exceptions raised while executing in Rust code will be returned as an FFI error.

There is an additional `TraitName_PyBase` class that Nanobind generates. This is purely for stubgen purposes: Nanobind has to bind the [underlying abstract class](./cpp.md#traits) for stubgen, and create an implementation class for binding the abstract methods from Python.

### FFI Errors
[FFI errors must be specially defined when writing binding code](../attrs/fallible_callback_returns.md). The Nanobind backend also provides an additional helper method for users of your binding code if they wish to learn more about an FFI error:

`lib_name.get_last_ffi_error()` will return an unraised exception object that was any exception that was thrown as the result of an exception occurring at a callback or trait method. This can either be:

1. Python raised an exception in the callback/trait.
2. Nanobind failed to convert the type into something the trait/callback expected.

Note that for each of these, a proper location of *where* the error occurred (i.e., `__traceback__`) is only available for Python 3.12+. Support is theoretically possible for 3.11 and below, but has yet to be implemented.

The user may then `raise` the exception, or investigate it further based on the FFI Error they've received.

## Debugging
Nanobind `.pyd` files can be stepped through using any debugger. As long as you've built the `.pyd` file with debugging symbols, you can attach to any running Python process that has the `.pyd` imported. Here are the steps:

1. Launch a Python process and import the library.
2. Get the PID of the Python process (`import os; print(os.getpid())`)
3. Attach the debugger to the process (for LLDB, this is `lldb -p PID`).
4. Add breakpoints as you would normally.

Alternately, you can use [`breakpoint()`](https://docs.python.org/3/library/functions.html#breakpoint) right before the code you wish to debug, and follow from step 2 above.

## Slices Copying on the Boundary
Nanobind supports taking slices:

```
#[diplomat::bridge]
mod ffi {
    #[diplomat::attr(auto, abi_compatible)]
    pub struct Foo {
        x: i32,
        y : i32
    }

    impl Foo {
        pub fn takes_slice(sl : &[Foo]) {
            for s in sl.iter() {
                println!("{}", s.x);
            }
        }
    }
}
```

However, note that this is a *copy* of the slice. Diplomat's bindings will automatically do conversion for immutable slice types, by copying to a list type that Nanobind understands. However, if you wish to pass over a reference to a given list, Diplomat will automatically generate a `TSlice` type (i.e., `somelib.FooSlice`):

```python
f = somelib.FooSlice([somelib.Foo(x=10, y=10)])
somelib.Foo.takes_slice(f)
```
Which will copy the slice's memory.

### Explanation

Converting Rust types to and from Python is not straightforward. Every `list` object in Python is a [sequence of `PyObject` types](https://docs.python.org/3/c-api/list.html) in C. For passing information to and from Rust, this makes straightforward conversion extremely difficult. Instead, nanobind will copy Python types into C++ memory layouts it understands.

This is why we the `somelib.FooSlice` type exists. In nanobind terminology, this is a [bound object](https://nanobind.readthedocs.io/en/latest/exchanging.html#option-2-bindings), or a class that exists in Python that allows us to easily grab its memory and manipulate in C++. Any `list` you pass into a parameter that takes `&[Foo]` as an input type will copy the contents of the `list` upon conversion into C/C++ into `somelib.FooSlice`.


## Async Nanobind
Diplomat's Nanobind backend is currently based on [Python's GIL](https://wiki.python.org/moin/GlobalInterpreterLock) for much of its codegen and templating. This keeps synchronicity relatively straightforward, but for asynchronous functions this may require extra configuration on your end.

Say we have two methods:
```rs
#[diplomat::bridge]
mod ffi {
    pub fn long_running_async() {
        calls_long_running_async();
    }

    pub fn run_callback(f : impl Fn()) {
        f();
    }
}
```

And we call these methods in order:

```py
somelib.long_running_async()
somelib.run_callback(lambda: pass)
```

Then the GIL will lock and the program will freeze. When Rust calls into `f()`, Nanobind attempts to acquire the GIL, which is already held by `somelib.long_running_async`.

Nanobind generally requires the GIL [when attempting to call into C++](https://github.com/wjakob/nanobind/blob/73223b97e28909eb8fc7e83213c352c020a854f6/src/common.cpp#L282), which in turn will hold the GIL while our async Rust function is being run. 

To get around this, for any functions which may be long running and asynchronous, you will want to use [Custom Extra Code](../attrs/custom_extra_code.md) to mark a method with the [`nb::call_guard<nb::gil_scoped_release>`](https://nanobind.readthedocs.io/en/latest/api_core.html#gil-management) attribute. With this attribute present, Nanobind will call [PyEval_SaveThread](https://docs.python.org/3/c-api/threads.html#c.PyEval_SaveThread) at the start of the bound method, and will call [PyEval_RestoreThread](https://docs.python.org/3/c-api/threads.html#c.PyEval_RestoreThread) when the bound method has finished executing.

Asynchronous methods through Nanobind currently require configuration through `custom_extra_code` as Diplomat currently makes no guarantees about the consequences of releasing the GIL when calling into asynchronous Rust. It is up to you to ensure correctness.

See [https://github.com/rust-diplomat/diplomat/issues/1196](https://github.com/rust-diplomat/diplomat/issues/1196) for more.

{{supports("nanobind")}}