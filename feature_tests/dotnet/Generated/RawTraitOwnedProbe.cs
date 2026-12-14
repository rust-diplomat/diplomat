using System;
using System.Runtime.InteropServices;
using Somelib;
using Somelib.Diplomat;

namespace Somelib.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct TraitOwnedProbe
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "TraitOwnedProbe_tag", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern int Tag(TraitOwnedProbe* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "TraitOwnedProbe_live_count", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern nuint LiveCount();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "TraitOwnedProbe_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(TraitOwnedProbe* handle);
}