# Documentation

Some Diplomat backends support converting documentation comments into each language's native comments. Rust doc syntax will be converted to markdown.

A limited amount of intra-doc-links are supported: it is possible to link to custom _types_ (but not methods or variants) using ``[`FooBar`]`` syntax, like Rust.

Furthermore, you can use `#[diplomat::doc_link(path::to::rust::type, Struct)]` to autogenerate links for to published docs, which typically show up as a "See the \<link\> for more information." at the bottom of the docs for the given item. Since Diplomat cannot do resolution on other crates, it relies on the `doc_link` annotation to provide the kind of Rust item or doc page being linked to. An additional `compact` parameter can be passed in case you wish to provide multiple `doc_link`s that are to be collapsed into a single "Additional information: 1, 2, 3" line.

`rust_link` is the older name for `doc_link` and still works.

Put together, this might look something like the following:

```rust
#[diplomat::bridge]
mod ffi {
    use my_thingy::MyThingy;

    /// A Thingy
    #[diplomat::doc_link(my_thingy::MyThingy, Struct)]
    #[diplomat::opaque]
    pub struct Thingy(MyThingy);

    #[diplomat::enum_convert(my_thingy::SpeedSetting)]
    #[diplomat::doc_link(my_thingy::SpeedSetting, Enum)]
    pub enum SpeedSetting {
        Fast, Medium, Slow
    }

    #[diplomat::enum_convert(my_thingy::ThingyStatus)]
    #[diplomat::doc_link(my_thingy::ThingyStatus, Enum)]
    pub enum ThingyStatus {
        Good,
        Bad
    }

    impl Thingy {
        /// Make a [`Thingy`]!
        #[diplomat::doc_link(my_thingy::MyThingy::new, FnInStruct)]
        pub fn create(speed: SpeedSetting) -> Box<Thingy> {
            Box::new(Thingy(MyThingy::new(speed.into())))
        }

        /// Get the status
        #[diplomat::doc_link(my_thingy::MyThingy::get_status, FnInStruct)]
        pub fn get_status(&self) -> ThingyStatus {
            self.0.get_status().into()
        }
    }
}
```

The full list of item kinds recognized by `doc_link` is:

 - `Struct`
 - `StructField`
 - `Enum`
 - `EnumVariant`
 - `EnumVariantField`
 - `Trait`
 - `FnInStruct`
 - `FnInTypedef`
 - `FnInEnum`
 - `FnInTrait`
 - `DefaultFnInTrait`
 - `Fn`
 - `Mod`
 - `Constant`
 - `AssociatedConstantInEnum`
 - `AssociatedConstantInTrait`
 - `AssociatedConstantInStruct`
 - `Macro`
 - `AssociatedTypeInEnum`
 - `AssociatedTypeInTrait`
 - `AssociatedTypeInStruct`
 - `Typedef`

## Backend Specific Documentation
If you want documentation that only appears in certain backends, you can use `#[diplomat::docs(*)]` and [config language](./config.md) to specify which comments will appear in which backend:

```rs
#[diplomat::bridge]
mod ffi {
    /// This comment will be shown everywhere.
    /// This comment will also be shown everywhere.
    #[diplomat::docs(cpp)]
    /// This comment will only be shown in C++.
    /// ```cpp
    /// void sampleCodeHere();
    /// ```
    #[diplomat::docs(not(js))]
    /// This comment will be shown everywhere BUT JS.
    /// ```js
    /// sampleCodeHere();
    /// ```
    #[diplomat::docs(*)]
    /// This comment will be shown everywhere, again.
    pub struct MyZST;
}

```
