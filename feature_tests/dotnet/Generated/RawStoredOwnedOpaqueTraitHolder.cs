using System;
using System.Runtime.InteropServices;
using Somelib;
using Somelib.Diplomat;

namespace Somelib.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct StoredOwnedOpaqueTraitHolder
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "StoredOwnedOpaqueTraitHolder_new", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern StoredOwnedOpaqueTraitHolder* New(DiplomatTraitStruct_DotnetOwnedOpaqueTrait t);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "StoredOwnedOpaqueTraitHolder_call_mixed", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultIntFFIError CallMixed(StoredOwnedOpaqueTraitHolder* handle, [MarshalAs(UnmanagedType.U1)] bool withSecond);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "StoredOwnedOpaqueTraitHolder_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(StoredOwnedOpaqueTraitHolder* handle);
}