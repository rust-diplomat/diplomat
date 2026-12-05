using System;
using System.Runtime.InteropServices;

namespace Somelib.Raw;

using Somelib;
using Somelib.Diplomat;

[StructLayout(LayoutKind.Sequential)]
internal partial struct DiplomatResultVoidMyZst
{

    public DiplomatBool IsOk;

    internal static DiplomatResultVoidMyZst FromOk() => new DiplomatResultVoidMyZst
    {
        IsOk = true,
    };

    internal static DiplomatResultVoidMyZst FromErr() => new DiplomatResultVoidMyZst
    {
        IsOk = false,
    };
}