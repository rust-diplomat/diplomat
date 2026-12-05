using System;
using System.Runtime.InteropServices;

namespace Somelib.Raw;

using Somelib;
using Somelib.Diplomat;

[StructLayout(LayoutKind.Sequential)]
internal partial struct DiplomatResultResultOpaqueErrorEnum
{
    [StructLayout(LayoutKind.Explicit)]
    private unsafe struct InnerUnion
    {
        [FieldOffset(0)] internal ResultOpaque* ok;
        [FieldOffset(0)] internal ErrorEnum err;
    }

    private InnerUnion _inner;

    public DiplomatBool IsOk;
    public unsafe ResultOpaque* Ok => IsOk ? _inner.ok : throw new InvalidOperationException("Result does not contain Ok value");
    public ErrorEnum Err => !IsOk ? _inner.err : throw new InvalidOperationException("Result does not contain Err value");

    internal static unsafe DiplomatResultResultOpaqueErrorEnum FromOk(ResultOpaque* ok) => new DiplomatResultResultOpaqueErrorEnum
    {
        _inner = new InnerUnion { ok = ok },
        IsOk = true,
    };

    internal static DiplomatResultResultOpaqueErrorEnum FromErr(ErrorEnum err) => new DiplomatResultResultOpaqueErrorEnum
    {
        _inner = new InnerUnion { err = err },
        IsOk = false,
    };
}