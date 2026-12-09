using System;
using System.Runtime.InteropServices;

namespace Somelib.Raw;

using Somelib;
using Somelib.Diplomat;

[StructLayout(LayoutKind.Sequential)]
internal partial struct DiplomatResultOpaqueThinIterUnit
{
    [StructLayout(LayoutKind.Explicit)]
    private unsafe struct InnerUnion
    {
        [FieldOffset(0)] internal OpaqueThinIter* ok;
    }

    private InnerUnion _inner;

    public DiplomatBool IsOk;
    public unsafe OpaqueThinIter* Ok => IsOk ? _inner.ok : throw new InvalidOperationException("Result does not contain Ok value");

    internal static unsafe DiplomatResultOpaqueThinIterUnit FromOk(OpaqueThinIter* ok) => new DiplomatResultOpaqueThinIterUnit
    {
        _inner = new InnerUnion { ok = ok },
        IsOk = true,
    };

    internal static DiplomatResultOpaqueThinIterUnit FromErr() => new DiplomatResultOpaqueThinIterUnit
    {
        IsOk = false,
    };
}