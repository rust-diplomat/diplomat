using System;
using System.Runtime.InteropServices;

namespace Somelib.Raw;

using Somelib;
using Somelib.Diplomat;

[StructLayout(LayoutKind.Sequential)]
internal partial struct DiplomatResultVoidFFIError
{
    [StructLayout(LayoutKind.Explicit)]
    private unsafe struct InnerUnion
    {
        [FieldOffset(0)] internal FFIError err;
    }

    private InnerUnion _inner;

    public DiplomatBool IsOk;
    public FFIError Err => !IsOk ? _inner.err : throw new InvalidOperationException("Result does not contain Err value");

    internal static DiplomatResultVoidFFIError FromOk() => new DiplomatResultVoidFFIError
    {
        IsOk = true,
    };

    internal static DiplomatResultVoidFFIError FromErr(FFIError err) => new DiplomatResultVoidFFIError
    {
        _inner = new InnerUnion { err = err },
        IsOk = false,
    };
}