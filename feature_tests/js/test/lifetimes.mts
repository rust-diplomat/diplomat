import test from 'ava';
import { Foo } from "diplomat-wasm-js-feature-tests";

test("Foo", (t) => {
	let f = new Foo("This is a test string.");
	t.not(f.ffiValue, null);

	let returning = f.asReturning();
	t.is(returning.bytes.toString(), "This is a test string.");

	let b = f.bar.foo.asReturning().bytes;
	t.is(b.toString(), "This is a test string.");

	t.is(Foo.newOpt(null), null);
	let fOpt = Foo.newOpt("This is an optional test string.");
	t.not(fOpt, null);
	t.is(fOpt!.asReturning().bytes.toString(), "This is an optional test string.");

	const hugeOpt = "a".repeat(4_000_000) + "!";
	const fOptLarge = Foo.newOpt(hugeOpt);
	t.not(fOptLarge, null);
	t.is(fOptLarge!.asReturning().bytes.toString(), hugeOpt);
});