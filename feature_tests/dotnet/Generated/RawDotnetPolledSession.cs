using System;
using System.Runtime.InteropServices;
using Somelib;
using Somelib.Diplomat;

namespace Somelib.Raw;

[StructLayout(LayoutKind.Sequential)]
internal partial struct DotnetPolledSession
{

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "DotnetPolledSession_new", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DotnetPolledSession* New();

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "DotnetPolledSession_submit_bytes", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern nuint SubmitBytes(DotnetPolledSession* handle, DiplomatSliceU8 data);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "DotnetPolledSession_copy_into", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern nuint CopyInto(DotnetPolledSession* handle, DiplomatSliceMutU8 @out);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "DotnetPolledSession_poll_events", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultIntFFIError PollEvents(DotnetPolledSession* handle, DiplomatTraitStruct_StoredDotnetTrait handler);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "DotnetPolledSession_poll_callback", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern DiplomatResultIntFFIError PollCallback(DotnetPolledSession* handle, DiplomatCallback cb);

    [DllImport(DiplomatNativeLib.Name, EntryPoint = "DotnetPolledSession_destroy", CallingConvention = CallingConvention.Cdecl)]
    internal static unsafe extern void Destroy(DotnetPolledSession* handle);
}