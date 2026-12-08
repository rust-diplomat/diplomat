using System;
using System.Runtime.InteropServices;
using Somelib;
using Somelib.Diplomat;

namespace Somelib.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct CallbackSliceBuf
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "CallbackSliceBuf_new", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern CallbackSliceBuf* New(DiplomatSliceU8 data);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "CallbackSliceBuf_borrow", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatSliceU8 Borrow(CallbackSliceBuf* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "CallbackSliceBuf_clear", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Clear(CallbackSliceBuf* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "CallbackSliceBuf_len", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern nuint Len(CallbackSliceBuf* handle);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "CallbackSliceBuf_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(CallbackSliceBuf* handle);
}