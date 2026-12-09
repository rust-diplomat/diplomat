using System;
using System.Runtime.InteropServices;
using Somelib;
using Somelib.Diplomat;

namespace Somelib.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct SpanCallbackHolder
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "SpanCallbackHolder_new", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern SpanCallbackHolder* New(DiplomatCallback func);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "SpanCallbackHolder_call", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultNUIntFFIError Call(SpanCallbackHolder* handle, CallbackSliceBuf* buf);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "SpanCallbackHolder_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(SpanCallbackHolder* handle);
}