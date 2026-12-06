using System;
using System.Runtime.InteropServices;

namespace Somelib.Raw;

using Somelib;
using Somelib.Diplomat;

[StructLayout(LayoutKind.Sequential)]
internal partial struct DiplomatResultOpaqueSliceViewSliceParseError
{
    [StructLayout(LayoutKind.Explicit)]
    private unsafe struct InnerUnion
    {
        [FieldOffset(0)] internal OpaqueSliceView* ok;
        [FieldOffset(0)] internal SliceParseError* err;
    }

    private InnerUnion _inner;

    public DiplomatBool IsOk;
    public unsafe OpaqueSliceView* Ok => IsOk ? _inner.ok : throw new InvalidOperationException("Result does not contain Ok value");
    public unsafe SliceParseError* Err => !IsOk ? _inner.err : throw new InvalidOperationException("Result does not contain Err value");

    internal static unsafe DiplomatResultOpaqueSliceViewSliceParseError FromOk(OpaqueSliceView* ok) => new DiplomatResultOpaqueSliceViewSliceParseError
    {
        _inner = new InnerUnion { ok = ok },
        IsOk = true,
    };

    internal static unsafe DiplomatResultOpaqueSliceViewSliceParseError FromErr(SliceParseError* err) => new DiplomatResultOpaqueSliceViewSliceParseError
    {
        _inner = new InnerUnion { err = err },
        IsOk = false,
    };
}