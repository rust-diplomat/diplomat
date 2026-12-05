using System;
using System.Runtime.InteropServices;
using Somelib;
using Somelib.Diplomat;

namespace Somelib.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct CallbackHolder
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "CallbackHolder_new_fallible", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern CallbackHolder* NewFallible(DiplomatCallback func);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "CallbackHolder_call", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern int Call(CallbackHolder* handle, int a);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "CallbackHolder_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(CallbackHolder* handle);
}