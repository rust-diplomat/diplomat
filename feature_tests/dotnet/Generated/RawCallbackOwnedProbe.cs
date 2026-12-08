using System;
using System.Runtime.InteropServices;
using Somelib;
using Somelib.Diplomat;

namespace Somelib.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct CallbackOwnedProbe
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "CallbackOwnedProbe_tag", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern int Tag(CallbackOwnedProbe* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "CallbackOwnedProbe_live_count", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern nuint LiveCount();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "CallbackOwnedProbe_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(CallbackOwnedProbe* handle);
}