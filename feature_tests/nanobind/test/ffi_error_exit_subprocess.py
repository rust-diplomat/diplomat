import somelib

class RaisesInTrait(somelib.FallibleTesterTrait):
    def test_void_trait_fn(self):
        pass

    def test_result_output(self, x : int):
        raise Exception("Some exception!")

# Called in a function, so nothing at module level keeps the stored FFI error's objects alive
# until the interpreter shuts down.
def raise_in_trait():
    try:
        somelib.FallibleTraitWrapper.test_result_output(RaisesInTrait(), 0)
    except Exception:
        pass

raise_in_trait()
