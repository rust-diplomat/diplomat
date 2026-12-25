import test from "ava";
import { MyString, Float64Vec, Utf16Wrap } from "diplomat-wasm-js-feature-tests";

test("MyString functionality", (t) => {
  let str = new MyString("This is a test value.");
  t.is(str.str, "This is a test value.");
});

test("Utf16Wrap", (t) => {
  let s = new Utf16Wrap("A const str with non byte char: 𐐷 which is a DiplomatChar,");
  t.is(s.borrowCont(), "A const str with non byte char: 𐐷 which is a DiplomatChar,");
});

test("String List", (t) => {
  let str = MyString.newFromFirst(["This", "is", "a", "test."]);
  t.is(str.str, "This");
});

test("MyString borrow", (t) => {
  let str = new MyString("This is a test.");
  t.is(str.borrow(), "This is a test.");
});

test("Float64Vec", (t) => {
  let input = [1, 2, 3, 4, 5];
  let data = Float64Vec.newIsize(input);
  t.deepEqual(data.borrow(), input);
});

test("Float64Vec from chars", (t) => {
  let data = Float64Vec.newChar([65, 66]);
  t.deepEqual(data.borrow(), [65, 66]);
});

test("String Owned", async (t) => {
  let s = MyString.newOwned("This is a test.");
  t.is(s.borrow(), "This is a test.");
});

test("MyString List", (t) => {
  let arr = [new MyString("A"), new MyString(" B "), new MyString("C")];
  t.is(MyString.sliceOfOpaques(arr), "A B C");
});

test("Sliceable Opaque Optional", (t) => {
  let arr = [new MyString("A"), null, new MyString("C")];
  t.is(MyString.optionalSliceOfOpaques(arr), `Some(MyString("A")) None Some(MyString("C")) `)
});

test("String List across Wasm memory growth", (t) => {
  const hugeUtf8 = "a".repeat(4_000_000) + "z";
  const fromUtf8 = MyString.newFromFirst([hugeUtf8, "b".repeat(4_000_000)]);
  t.is(fromUtf8.str, hugeUtf8);

  const hugeUtf16 = "c".repeat(4_000_000) + "w";
  const fromUtf16 = MyString.newFromUtf16([hugeUtf16, "d".repeat(4_000_000)]);
  t.is(fromUtf16.str, hugeUtf16);
});