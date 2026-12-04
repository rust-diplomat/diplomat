using System;
using System.Runtime.InteropServices;

namespace Somelib.Raw;

using Somelib;
using Somelib.Diplomat;

[StructLayout(LayoutKind.Sequential)]
internal partial struct DiplomatResultVoidResultOpaque
{
    [StructLayout(LayoutKind.Explicit)]
    private unsafe struct InnerUnion
    {
        [FieldOffset(0)] internal ResultOpaque* err;
    }

    private InnerUnion _inner;

    public DiplomatBool IsOk;
    public unsafe ResultOpaque* Err => !IsOk ? _inner.err : throw new InvalidOperationException("Result does not contain Err value");

    internal static DiplomatResultVoidResultOpaque FromOk() => new DiplomatResultVoidResultOpaque
    {
        IsOk = true,
    };

    internal static unsafe DiplomatResultVoidResultOpaque FromErr(ResultOpaque* err) => new DiplomatResultVoidResultOpaque
    {
        _inner = new InnerUnion { err = err },
        IsOk = false,
    };
}