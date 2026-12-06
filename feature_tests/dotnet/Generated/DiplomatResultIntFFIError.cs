using System;
using System.Runtime.InteropServices;

namespace Somelib.Raw;

using Somelib;
using Somelib.Diplomat;

[StructLayout(LayoutKind.Sequential)]
internal partial struct DiplomatResultIntFFIError
{
    [StructLayout(LayoutKind.Explicit)]
    private unsafe struct InnerUnion
    {
        [FieldOffset(0)] internal int ok;
        [FieldOffset(0)] internal FFIError err;
    }

    private InnerUnion _inner;

    public DiplomatBool IsOk;
    public int Ok => IsOk ? _inner.ok : throw new InvalidOperationException("Result does not contain Ok value");
    public FFIError Err => !IsOk ? _inner.err : throw new InvalidOperationException("Result does not contain Err value");

    internal static DiplomatResultIntFFIError FromOk(int ok) => new DiplomatResultIntFFIError
    {
        _inner = new InnerUnion { ok = ok },
        IsOk = true,
    };

    internal static DiplomatResultIntFFIError FromErr(FFIError err) => new DiplomatResultIntFFIError
    {
        _inner = new InnerUnion { err = err },
        IsOk = false,
    };
}