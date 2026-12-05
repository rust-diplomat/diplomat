using System;
using System.Runtime.InteropServices;

namespace Somelib.Raw;

using Somelib;
using Somelib.Diplomat;

[StructLayout(LayoutKind.Sequential)]
internal partial struct DiplomatResultBoolFFIError
{
    [StructLayout(LayoutKind.Explicit)]
    private unsafe struct InnerUnion
    {
        [FieldOffset(0)] internal byte ok;
        [FieldOffset(0)] internal FFIError err;
    }

    private InnerUnion _inner;

    public DiplomatBool IsOk;
    public bool Ok => IsOk ? _inner.ok != 0 : throw new InvalidOperationException("Result does not contain Ok value");
    public FFIError Err => !IsOk ? _inner.err : throw new InvalidOperationException("Result does not contain Err value");

    internal static DiplomatResultBoolFFIError FromOk(bool ok) => new DiplomatResultBoolFFIError
    {
        _inner = new InnerUnion { ok = ok ? (byte)1 : (byte)0 },
        IsOk = true,
    };

    internal static DiplomatResultBoolFFIError FromErr(FFIError err) => new DiplomatResultBoolFFIError
    {
        _inner = new InnerUnion { err = err },
        IsOk = false,
    };
}