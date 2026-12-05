using System;
using System.Runtime.InteropServices;
using Somelib;
using Somelib.Diplomat;

namespace Somelib.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct MutableCallbackHolder
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "MutableCallbackHolder_new_fallible", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern MutableCallbackHolder* NewFallible(DiplomatCallback func);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "MutableCallbackHolder_call", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern int Call(MutableCallbackHolder* handle, int a);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "MutableCallbackHolder_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(MutableCallbackHolder* handle);
}