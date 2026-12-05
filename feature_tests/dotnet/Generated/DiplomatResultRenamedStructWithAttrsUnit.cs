using System;
using System.Runtime.InteropServices;

namespace Somelib.Raw;

using Somelib;
using Somelib.Diplomat;

[StructLayout(LayoutKind.Sequential)]
internal partial struct DiplomatResultRenamedStructWithAttrsUnit
{
    [StructLayout(LayoutKind.Explicit)]
    private unsafe struct InnerUnion
    {
        [FieldOffset(0)] internal RenamedStructWithAttrs ok;
    }

    private InnerUnion _inner;

    public DiplomatBool IsOk;
    public RenamedStructWithAttrs Ok => IsOk ? _inner.ok : throw new InvalidOperationException("Result does not contain Ok value");

    internal static DiplomatResultRenamedStructWithAttrsUnit FromOk(RenamedStructWithAttrs ok) => new DiplomatResultRenamedStructWithAttrsUnit
    {
        _inner = new InnerUnion { ok = ok },
        IsOk = true,
    };

    internal static DiplomatResultRenamedStructWithAttrsUnit FromErr() => new DiplomatResultRenamedStructWithAttrsUnit
    {
        IsOk = false,
    };
}