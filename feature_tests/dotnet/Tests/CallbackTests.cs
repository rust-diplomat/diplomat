using System;
using System.Runtime.CompilerServices;
using System.Runtime.InteropServices;
using System.Threading.Tasks;
using Somelib;
using Xunit;

namespace Somelib.FeatureTests;

// `impl Fn` / `impl FnMut` parameters: Rust calls back into a managed delegate,
// either during the call that received it or later, from the object that kept it.
public class CallbackTests
{
    // The object a test's delegate captures. Once Rust lets go of the delegate,
    // nothing else holds this, so it can be collected.
    private sealed class Captured
    {
        public int Calls;
    }

    [Fact]
    public void Callback_ReceivesArgumentAndReturnsValue()
    {
        // Rust calls `f(10 + x)`.
        Assert.Equal(30, CallbackWrapper.TestMultiArgCallbackFallible(v => v * 2, 5));
    }

    [Fact]
    public void Callback_WithoutArgumentsOrReturnValue_IsCalledOnce()
    {
        int calls = 0;
        Assert.Equal(-5, CallbackWrapper.TestNoArgsFallible(() => calls++));
        Assert.Equal(1, calls);
    }

    [Fact]
    public void Callback_ReceivesStructByValue()
    {
        // Rust passes `CallbackTestingStruct { x: 1, y: 5 }`.
        Assert.Equal(15, CallbackWrapper.TestCbWithStructFallible(s => s.X * 10 + s.Y));
    }

    [Fact]
    public void TwoCallbacks_EachRunsItsOwnDelegate()
    {
        // Rust returns `f() + g(5)`.
        Assert.Equal(107, CallbackWrapper.TestMultipleCbArgsFallible(() => 100, v => v + 2));
    }

    [Fact]
    public void NullCallback_Throws()
    {
        Assert.Throws<ArgumentNullException>(() => CallbackWrapper.TestNoArgsFallible(null!));
    }

    [Fact]
    public void StoredCallback_RunsOnLaterCalls()
    {
        CallbackHolder holder = CallbackHolder.NewFallible(v => v + 1);
        TestGc.DrainFinalizers();
        Assert.Equal(4, holder.Call(3));
        Assert.Equal(8, holder.Call(7));
        GC.KeepAlive(holder);
    }

    [Fact]
    public void StoredMutableCallback_KeepsItsState()
    {
        int total = 0;
        MutableCallbackHolder holder = MutableCallbackHolder.NewFallible(v => total += v);
        Assert.Equal(2, holder.Call(2));
        Assert.Equal(5, holder.Call(3));
        GC.KeepAlive(holder);
    }

    [MethodImpl(MethodImplOptions.NoInlining)]
    private static WeakReference CallOnce()
    {
        Captured captured = new Captured();
        CallbackWrapper.TestNoArgsFallible(() => captured.Calls++);
        Assert.Equal(1, captured.Calls);
        return new WeakReference(captured);
    }

    [Fact]
    public void Callback_IsReleasedWhenTheCallReturns()
    {
        WeakReference captured = CallOnce();
        TestGc.ForceUntil(() => !captured.IsAlive);
        Assert.False(captured.IsAlive);
    }

    [MethodImpl(MethodImplOptions.NoInlining)]
    private static (CallbackHolder, WeakReference) Store()
    {
        Captured captured = new Captured();
        CallbackHolder holder = CallbackHolder.NewFallible(v => v + captured.Calls++);
        return (holder, new WeakReference(captured));
    }

    [MethodImpl(MethodImplOptions.NoInlining)]
    private static WeakReference StoreThenDropHolder()
    {
        (CallbackHolder holder, WeakReference captured) = Store();
        TestGc.DrainFinalizers();
        Assert.True(captured.IsAlive);
        Assert.Equal(1, holder.Call(1));
        return captured;
    }

    [Fact]
    public void StoredCallback_LivesAsLongAsItsHolder()
    {
        WeakReference captured = StoreThenDropHolder();
        TestGc.ForceUntil(() => !captured.IsAlive);
        Assert.False(captured.IsAlive);
    }

    [Fact]
    public void Callback_ReceivesUtf8String()
    {
        string? seen = null;
        byte[]? rawBytes = null;
        int len = CallbackWrapper.TestStrCbArgFallible(utf8 =>
        {
            seen = utf8.ToString();
            rawBytes = utf8.Bytes.ToArray();
            return utf8.ByteLength;
        });

        Assert.Equal("bananna", seen);
        Assert.Equal(new byte[] { (byte)'b', (byte)'a', (byte)'n', (byte)'a', (byte)'n', (byte)'n', (byte)'a' }, rawBytes);
        Assert.Equal(7, len);
    }

    // Rust passes a view of its own `CallbackSliceBuf` memory to the callback,
    // so the span must point at the exact same address as `buf.Borrow()`, and
    // `BorrowLedger` must reject mutating `buf` while Rust holds `&CallbackSliceBuf`.
    [Fact]
    public void Callback_SeesRustMemoryWithoutACopy_AndBlocksOpaqueMutation()
    {
        CallbackSliceBuf buf = CallbackSliceBuf.New(new byte[] { 1, 2, 3 });
        IntPtr expectedAddr = IntPtr.Zero;
        IntPtr callbackAddr = IntPtr.Zero;
        byte[]? kept = null;

        // First verify pointer identity against `buf.Borrow()`, then dispose `view`
        // so no outer borrow lease remains active during the mutation-blocking check.
        using (var view = buf.Borrow())
        {
            view.WithSpan(expected =>
            {
                unsafe
                {
                    fixed (byte* p = expected)
                    {
                        expectedAddr = (IntPtr)p;
                    }
                }
                CallbackWrapper.TestOpaqueBufCb(buf, bytes =>
                {
                    unsafe
                    {
                        fixed (byte* p = bytes)
                        {
                            callbackAddr = (IntPtr)p;
                        }
                    }
                    kept = bytes.ToArray();
                });
            });
        }

        Assert.NotEqual(IntPtr.Zero, expectedAddr);
        Assert.Equal(expectedAddr, callbackAddr);
        Assert.Equal(new byte[] { 1, 2, 3 }, kept);

        // With `view` disposed, `TestOpaqueBufCb` itself is the sole holder of
        // `buf`'s Shared lease — verify it blocks `buf.Clear()` while allowing `buf.Len()`.
        bool checkedInsideCallback = false;
        CallbackWrapper.TestOpaqueBufCb(buf, bytes =>
        {
            Assert.Throws<InvalidOperationException>(() => buf.Clear());
            Assert.Equal((nuint)3, buf.Len());
            checkedInsideCallback = true;
        });
        Assert.True(checkedInsideCallback);

        // Letting a BorrowLedger conflict escape the callback must return FFIError.Ffi
        // with InvalidOperationException attached instead of crashing, and still release
        // the outer Shared lease once the call unwinds.
        FFIErrorException borrowEx = Assert.Throws<FFIErrorException>(() =>
            CallbackWrapper.TestOpaqueBufCb(buf, _ => buf.Clear()));
        Assert.Equal(FFIError.Ffi, borrowEx.Inner);
        Assert.IsType<InvalidOperationException>(borrowEx.InnerException);

        // Once `TestOpaqueBufCb` returns, the Shared lease is released and mutation works.
        buf.Clear();
        Assert.Equal((nuint)0, buf.Len());
    }

    [Fact]
    public void Callback_ReceivesAllSliceAndStringTypes_IncludingEmpty()
    {
        bool nonEmpty = CallbackWrapper.TestSlicesCb(false, (u8s, u16s, u32s, utf8, rawUtf8, utf16) =>
        {
            Assert.Equal(new byte[] { 1, 2, 255 }, u8s.ToArray());
            Assert.Equal(new ushort[] { 10, 65535 }, u16s.ToArray());
            Assert.Equal(new uint[] { 100, 0xDEAD_BEEFu }, u32s.ToArray());
            Assert.Equal("你好😀", utf8.ToString());
            Assert.Equal(10, utf8.ByteLength);
            Assert.Equal(4, utf8.ToString().Length);
            Assert.Equal(new byte[] { 0xFF, 0x00, (byte)'r', (byte)'a', (byte)'w' }, rawUtf8.ToArray());
            Assert.Equal("hi😀", utf16.ToString());
            return true;
        });
        Assert.True(nonEmpty);

        bool empty = CallbackWrapper.TestSlicesCb(true, (u8s, u16s, u32s, utf8, rawUtf8, utf16) =>
        {
            Assert.True(Unsafe.AreSame(ref MemoryMarshal.GetReference(u8s), ref MemoryMarshal.GetReference(ReadOnlySpan<byte>.Empty)));
            Assert.True(Unsafe.AreSame(ref MemoryMarshal.GetReference(u16s), ref MemoryMarshal.GetReference(ReadOnlySpan<ushort>.Empty)));
            Assert.True(Unsafe.AreSame(ref MemoryMarshal.GetReference(u32s), ref MemoryMarshal.GetReference(ReadOnlySpan<uint>.Empty)));
            Assert.True(Unsafe.AreSame(ref MemoryMarshal.GetReference(utf8.Bytes), ref MemoryMarshal.GetReference(ReadOnlySpan<byte>.Empty)));
            Assert.True(Unsafe.AreSame(ref MemoryMarshal.GetReference(rawUtf8), ref MemoryMarshal.GetReference(ReadOnlySpan<byte>.Empty)));
            Assert.True(Unsafe.AreSame(ref MemoryMarshal.GetReference(utf16), ref MemoryMarshal.GetReference(ReadOnlySpan<char>.Empty)));
            Assert.Equal(string.Empty, utf8.ToString());
            return u8s.IsEmpty && u16s.IsEmpty && u32s.IsEmpty && utf8.IsEmpty && rawUtf8.IsEmpty && utf16.IsEmpty;
        });
        Assert.True(empty);

        Assert.False(CallbackWrapper.TestSlicesCb(true, (_, _, _, _, _, _) => false));

        FFIErrorException boolEx = Assert.Throws<FFIErrorException>(() =>
            CallbackWrapper.TestSlicesCb(true, (_, _, _, _, _, _) => throw new ArgumentException("bool-cb")));
        Assert.Equal(FFIError.Ffi, boolEx.Inner);
        Assert.Equal("bool-cb", Assert.IsType<ArgumentException>(boolEx.InnerException).Message);
    }

    [Fact]
    public void Callback_ReceivesOwnedAndOptionalOwnedOpaques_AndTransfersOwnership()
    {
        CallbackBuffer? keptFirst = null;
        CallbackBuffer? keptSecond = null;

        CallbackWrapper.TestOwnedOpaqueCb(true, (tag, first, second) =>
        {
            Assert.Equal("tag", tag.ToString());
            keptFirst = first;
            keptSecond = second;
        });

        using (keptFirst)
        using (keptSecond)
        {
            Assert.NotNull(keptFirst);
            Assert.NotNull(keptSecond);
            Assert.Equal("owned-first", keptFirst!.Get());
            Assert.Equal("owned-second", keptSecond!.Get());
            keptFirst.Set("still-owned");
            Assert.Equal("still-owned", keptFirst.Get());
        }

        CallbackBuffer? keptOnly = null;
        CallbackWrapper.TestOwnedOpaqueCb(false, (tag, first, second) =>
        {
            Assert.Equal("tag", tag.ToString());
            Assert.Null(second);
            keptOnly = first;
        });

        using (keptOnly)
        {
            Assert.NotNull(keptOnly);
            Assert.Equal("owned-first", keptOnly!.Get());
        }

        // Throwing inside the callback after ownership transfer still propagates the error cleanly.
        FFIErrorException thrown = Assert.Throws<FFIErrorException>(() =>
            CallbackWrapper.TestOwnedOpaqueCb(true, (_, first, second) =>
            {
                using (first)
                using (second)
                {
                    throw new InvalidOperationException("owned-boom");
                }
            }));
        Assert.Equal(FFIError.Ffi, thrown.Inner);
        Assert.Equal("owned-boom", Assert.IsType<InvalidOperationException>(thrown.InnerException).Message);
    }

    [MethodImpl(MethodImplOptions.NoInlining)]
    private static void ReceiveSingleOwnedProbeAndRelease(bool throwInCallback)
    {
        if (throwInCallback)
        {
            FFIErrorException ex = Assert.Throws<FFIErrorException>(() =>
                CallbackWrapper.TestSingleOwnedOpaqueCb(probe =>
                {
                    Assert.Equal(42, probe.Tag());
                    Assert.Equal((nuint)1, CallbackOwnedProbe.LiveCount());
                    throw new InvalidOperationException("probe-boom");
                }));
            Assert.Equal(FFIError.Ffi, ex.Inner);
            Assert.Equal("probe-boom", Assert.IsType<InvalidOperationException>(ex.InnerException).Message);
        }
        else
        {
            CallbackWrapper.TestSingleOwnedOpaqueCb(probe =>
            {
                Assert.Equal(42, probe.Tag());
                Assert.Equal((nuint)1, CallbackOwnedProbe.LiveCount());
            });
        }
    }

    [MethodImpl(MethodImplOptions.NoInlining)]
    private static int ReceiveOptionalOwnedProbe(bool includeSome)
    {
        return CallbackWrapper.TestSingleOptOwnedOpaqueCb(includeSome, probe =>
        {
            if (includeSome)
            {
                Assert.NotNull(probe);
                Assert.Equal((nuint)1, CallbackOwnedProbe.LiveCount());
                return probe!.Tag();
            }
            Assert.Null(probe);
            Assert.Equal((nuint)0, CallbackOwnedProbe.LiveCount());
            return -1;
        });
    }

    [Fact]
    public void Callback_SingleOwnedOpaque_RunsRustDropExactlyOnce_OnNormalAndThrowPaths()
    {
        TestGc.ForceUntil(() => CallbackOwnedProbe.LiveCount() == (nuint)0);
        Assert.Equal((nuint)0, CallbackOwnedProbe.LiveCount());

        ReceiveSingleOwnedProbeAndRelease(throwInCallback: false);
        TestGc.ForceUntil(() => CallbackOwnedProbe.LiveCount() == (nuint)0);
        Assert.Equal((nuint)0, CallbackOwnedProbe.LiveCount());

        ReceiveSingleOwnedProbeAndRelease(throwInCallback: true);
        TestGc.ForceUntil(() => CallbackOwnedProbe.LiveCount() == (nuint)0);
        Assert.Equal((nuint)0, CallbackOwnedProbe.LiveCount());

        Assert.Equal(99, ReceiveOptionalOwnedProbe(includeSome: true));
        TestGc.ForceUntil(() => CallbackOwnedProbe.LiveCount() == (nuint)0);
        Assert.Equal((nuint)0, CallbackOwnedProbe.LiveCount());

        Assert.Equal(-1, ReceiveOptionalOwnedProbe(includeSome: false));
        Assert.Equal((nuint)0, CallbackOwnedProbe.LiveCount());
    }

    [MethodImpl(MethodImplOptions.NoInlining)]
    private static (SpanCallbackHolder, WeakReference) StoreSpanCallback()
    {
        Captured captured = new Captured();
        SpanCallbackHolder holder = SpanCallbackHolder.New((label, bytes) =>
        {
            captured.Calls++;
            Assert.Equal("stored-😀", label.ToString());
            Assert.Equal(11, label.ByteLength);
            return (nuint)(label.ByteLength + bytes.Length + captured.Calls);
        });
        return (holder, new WeakReference(captured));
    }

    [MethodImpl(MethodImplOptions.NoInlining)]
    private static WeakReference UseStoredSpanCallbackThenDrop()
    {
        (SpanCallbackHolder holder, WeakReference captured) = StoreSpanCallback();
        CallbackSliceBuf buf = CallbackSliceBuf.New(new byte[] { 7, 8, 9 });
        TestGc.DrainFinalizers();
        Assert.True(captured.IsAlive);
        Assert.Equal((nuint)15, holder.Call(buf));
        Assert.Equal((nuint)16, holder.Call(buf));
        return captured;
    }

    [Fact]
    public void StoredSpanCallback_OnOpaque_SurvivesGcAndReleasesOnDrop()
    {
        WeakReference captured = UseStoredSpanCallbackThenDrop();
        TestGc.ForceUntil(() => !captured.IsAlive);
        Assert.False(captured.IsAlive);
        Assert.Throws<ArgumentNullException>(() => CallbackWrapper.TestStrCbArgFallible(null!));
        Assert.Throws<ArgumentNullException>(() => SpanCallbackHolder.New(null!));
    }

    [Fact]
    public void Callback_ExpectedError_PropagatesToRustAndBack()
    {
        CallbackWrapper.TestFfiError(() => { });

        FFIErrorException ex = Assert.Throws<FFIErrorException>(() =>
            CallbackWrapper.TestFfiError(() => throw new FFIErrorException(FFIError.User)));
        Assert.Equal(FFIError.User, ex.Inner);
        Assert.Null(ex.InnerException);

        Assert.Equal(
            FFIError.User,
            CallbackWrapper.TestFfiErrorAsOk(() => throw new FFIErrorException(FFIError.User)));
    }

    [Fact]
    public void Callback_UnexpectedException_BecomesFfiErrorWithoutCrashing()
    {
        FFIErrorException ex = Assert.Throws<FFIErrorException>(() =>
            CallbackWrapper.TestFfiError(() => throw new ArgumentException("boom")));
        Assert.Equal(FFIError.Ffi, ex.Inner);
        ArgumentException inner = Assert.IsType<ArgumentException>(ex.InnerException);
        Assert.Equal("boom", inner.Message);

        // An unexpected exception from a call that does not propagate Result<_, FFIError>
        // must not leak into any later call.
        Assert.Equal(
            FFIError.Ffi,
            CallbackWrapper.TestFfiErrorAsOk(() => throw new InvalidOperationException("stale")));

        FFIErrorException clean = Assert.Throws<FFIErrorException>(() =>
            CallbackWrapper.TestFfiError(() => throw new FFIErrorException(FFIError.Ffi)));
        Assert.Equal(FFIError.Ffi, clean.Inner);
        Assert.Null(clean.InnerException);

        // Nested fallible callbacks preserve the root-cause InnerException across layers.
        FFIErrorException nested = Assert.Throws<FFIErrorException>(() =>
            CallbackWrapper.TestFfiError(() =>
                CallbackWrapper.TestFfiError(() => throw new ArgumentException("deep"))));
        Assert.Equal(FFIError.Ffi, nested.Inner);
        ArgumentException nestedInner = Assert.IsType<ArgumentException>(nested.InnerException);
        Assert.Equal("deep", nestedInner.Message);

        // A stored 'static callback throwing an unexpected exception returns FFIError.Ffi cleanly
        // without crashing the process (and without retaining/attaching InnerException).
        SpanCallbackHolder holder = SpanCallbackHolder.New((_, _) => throw new InvalidOperationException("stored"));
        CallbackSliceBuf buf = CallbackSliceBuf.New(new byte[] { 1, 2 });
        FFIErrorException storedEx = Assert.Throws<FFIErrorException>(() => holder.Call(buf));
        Assert.Equal(FFIError.Ffi, storedEx.Inner);
        Assert.Null(storedEx.InnerException);

        // A second invocation in the same native call must clear any unhandled exception
        // recorded by an earlier failed invocation on the same callback box.
        FFIErrorException retryEx = Assert.Throws<FFIErrorException>(() =>
            CallbackWrapper.TestClearStaleExceptionOnRetry(attempt =>
            {
                if (attempt == 1)
                {
                    throw new ArgumentException("stale-first");
                }
            }));
        Assert.Equal(FFIError.Ffi, retryEx.Inner);
        Assert.Null(retryEx.InnerException);
    }

    [Fact]
    public void Callback_WithDiplomatWrite_ReturnsStringAndPropagatesErrors()
    {
        Assert.Equal("val=42", CallbackWrapper.TestWriteWithCb(v => v + 22));

        FFIErrorException userErr = Assert.Throws<FFIErrorException>(() =>
            CallbackWrapper.TestWriteWithCb(_ => throw new FFIErrorException(FFIError.User)));
        Assert.Equal(FFIError.User, userErr.Inner);
        Assert.Null(userErr.InnerException);

        FFIErrorException unexpected = Assert.Throws<FFIErrorException>(() =>
            CallbackWrapper.TestWriteWithCb(_ => throw new ArgumentException("write-boom")));
        Assert.Equal(FFIError.Ffi, unexpected.Inner);
        Assert.Equal("write-boom", Assert.IsType<ArgumentException>(unexpected.InnerException).Message);
    }

    private static async void AsyncVoidHelper()
    {
        await Task.Yield();
    }

    [Fact]
    public void AsyncVoidCallback_IsRejectedBeforeEnteringRust()
    {
        Assert.Throws<ArgumentException>(() =>
            CallbackWrapper.TestNoArgsFallible(async () => await Task.Yield()));

        Assert.Throws<ArgumentException>(() =>
            CallbackWrapper.TestNoArgsFallible(AsyncVoidHelper));

        Action combined = () => { };
        combined += AsyncVoidHelper;
        Assert.Throws<ArgumentException>(() =>
            CallbackWrapper.TestNoArgsFallible(combined));
    }

    [Fact]
    public void Callback_ReturnsEnumAndStruct_AcrossFfi()
    {
        CallbackTestingStruct resTrue = CallbackWrapper.TestEnumAndStructReturnCb(
            true,
            (flag, e) =>
            {
                Assert.True(flag);
                Assert.Equal(FFIError.User, e);
                return FFIError.User;
            },
            s => new CallbackTestingStruct { X = s.X + 1, Y = s.Y + 2 });
        Assert.Equal(11, resTrue.X);
        Assert.Equal(22, resTrue.Y);

        CallbackTestingStruct resFalse = CallbackWrapper.TestEnumAndStructReturnCb(
            false,
            (flag, _) =>
            {
                Assert.False(flag);
                return FFIError.Ffi;
            },
            s => new CallbackTestingStruct { X = s.X * 2, Y = s.Y * 2 });
        Assert.Equal(-20, resFalse.X);
        Assert.Equal(60, resFalse.Y);

        CallbackEnumStruct validEnumStruct = CallbackWrapper.TestEnumStructReturnCb(
            () => new CallbackEnumStruct { Flag = true, Err = FFIError.User });
        Assert.True(validEnumStruct.Flag);
        Assert.Equal(FFIError.User, validEnumStruct.Err);
    }

    [Fact]
    public void Callback_InvalidEnumDiscriminants_BecomeArgumentOutOfRangeException()
    {
        FFIErrorException badErr = Assert.Throws<FFIErrorException>(() =>
            CallbackWrapper.TestFfiError(() => throw new FFIErrorException((FFIError)999)));
        Assert.Equal(FFIError.Ffi, badErr.Inner);
        Assert.IsType<ArgumentOutOfRangeException>(badErr.InnerException);

        FFIErrorException badOkEnum = Assert.Throws<FFIErrorException>(() =>
            CallbackWrapper.TestEnumAndStructReturnCb(
                true,
                (_, _) => (FFIError)999,
                s => s));
        Assert.Equal(FFIError.Ffi, badOkEnum.Inner);
        Assert.IsType<ArgumentOutOfRangeException>(badOkEnum.InnerException);

        FFIErrorException badStructEnum = Assert.Throws<FFIErrorException>(() =>
            CallbackWrapper.TestEnumStructReturnCb(
                () => new CallbackEnumStruct { Flag = true, Err = (FFIError)999 }));
        Assert.Equal(FFIError.Ffi, badStructEnum.Inner);
        Assert.IsType<ArgumentOutOfRangeException>(badStructEnum.InnerException);
    }

    [MethodImpl(MethodImplOptions.NoInlining)]
    private static WeakReference CreateFirstThenFailSecondCallback()
    {
        Captured captured = new Captured();
        Assert.Throws<ArgumentException>(() =>
            CallbackWrapper.TestTwoActionCallbacks(
                () => captured.Calls++,
                async () => await Task.Yield()));
        Assert.Equal(0, captured.Calls);
        return new WeakReference(captured);
    }

    [Fact]
    public void MultipleCallbacks_RollbackFreesFirstHandle_AndCoalescesExceptions()
    {
        WeakReference captured = CreateFirstThenFailSecondCallback();
        TestGc.ForceUntil(() => !captured.IsAlive);
        Assert.False(captured.IsAlive);

        FFIErrorException fromFirst = Assert.Throws<FFIErrorException>(() =>
            CallbackWrapper.TestTwoActionCallbacks(
                () => throw new ArgumentException("first"),
                () => { }));
        Assert.Equal(FFIError.Ffi, fromFirst.Inner);
        Assert.Equal("first", Assert.IsType<ArgumentException>(fromFirst.InnerException).Message);

        FFIErrorException fromSecond = Assert.Throws<FFIErrorException>(() =>
            CallbackWrapper.TestTwoActionCallbacks(
                () => { },
                () => throw new InvalidOperationException("second")));
        Assert.Equal(FFIError.Ffi, fromSecond.Inner);
        Assert.Equal("second", Assert.IsType<InvalidOperationException>(fromSecond.InnerException).Message);
    }
}
