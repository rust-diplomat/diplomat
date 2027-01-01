import subprocess
import os
import sys

def test_exit_after_ffi_error():
    # The last FFI error is held until exit, releasing it must not crash the interpreter.
    dir_path = os.path.dirname(os.path.realpath(__file__))
    out = subprocess.run([sys.executable, dir_path + "/ffi_error_exit_subprocess.py"], capture_output=True)
    assert out.returncode == 0, out.stderr
