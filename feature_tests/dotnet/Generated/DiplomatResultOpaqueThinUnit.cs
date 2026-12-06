using System;
using System.Runtime.InteropServices;

namespace Somelib.Raw;

using Somelib;
using Somelib.Diplomat;

[StructLayout(LayoutKind.Sequential)]
internal partial struct DiplomatResultOpaqueThinUnit
{
    [StructLayout(LayoutKind.Explicit)]
    private unsafe struct InnerUnion
    {
        [FieldOffset(0)] internal OpaqueThin* ok;
    }

    private InnerUnion _inner;

    public DiplomatBool IsOk;
    public unsafe OpaqueThin* Ok => IsOk ? _inner.ok : throw new InvalidOperationException("Result does not contain Ok value");

    internal static unsafe DiplomatResultOpaqueThinUnit FromOk(OpaqueThin* ok) => new DiplomatResultOpaqueThinUnit
    {
        _inner = new InnerUnion { ok = ok },
        IsOk = true,
    };

    internal static DiplomatResultOpaqueThinUnit FromErr() => new DiplomatResultOpaqueThinUnit
    {
        IsOk = false,
    };
}