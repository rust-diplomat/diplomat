using System;
using System.Runtime.InteropServices;
using Somelib;
using Somelib.Diplomat;

namespace Somelib.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct CallbackBuffer
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "CallbackBuffer_new", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern CallbackBuffer* New(DiplomatSliceU8 v);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "CallbackBuffer_set", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Set(CallbackBuffer* handle, DiplomatSliceU8 v);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "CallbackBuffer_get", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Get(CallbackBuffer* handle, DiplomatWrite* writeable);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "CallbackBuffer_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(CallbackBuffer* handle);
}