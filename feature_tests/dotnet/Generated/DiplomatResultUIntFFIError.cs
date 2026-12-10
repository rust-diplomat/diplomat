using System;
using System.Runtime.InteropServices;

namespace Somelib.Raw;

using Somelib;
using Somelib.Diplomat;

[StructLayout(LayoutKind.Sequential)]
internal partial struct DiplomatResultUIntFFIError
{
    [StructLayout(LayoutKind.Explicit)]
    private unsafe struct InnerUnion
    {
        [FieldOffset(0)] internal uint ok;
        [FieldOffset(0)] internal FFIError err;
    }

    private InnerUnion _inner;

    public DiplomatBool IsOk;
    public uint Ok => IsOk ? _inner.ok : throw new InvalidOperationException("Result does not contain Ok value");
    public FFIError Err => !IsOk ? _inner.err : throw new InvalidOperationException("Result does not contain Err value");

    internal static DiplomatResultUIntFFIError FromOk(uint ok) => new DiplomatResultUIntFFIError
    {
        _inner = new InnerUnion { ok = ok },
        IsOk = true,
    };

    internal static DiplomatResultUIntFFIError FromErr(FFIError err) => new DiplomatResultUIntFFIError
    {
        _inner = new InnerUnion { err = err },
        IsOk = false,
    };
}