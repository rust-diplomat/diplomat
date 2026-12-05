using System;
using System.Runtime.InteropServices;

namespace Somelib.Raw;

using Somelib;
using Somelib.Diplomat;

[StructLayout(LayoutKind.Sequential)]
internal partial struct DiplomatResultVoidUnit
{

    public DiplomatBool IsOk;

    internal static DiplomatResultVoidUnit FromOk() => new DiplomatResultVoidUnit
    {
        IsOk = true,
    };

    internal static DiplomatResultVoidUnit FromErr() => new DiplomatResultVoidUnit
    {
        IsOk = false,
    };
}