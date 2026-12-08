using System;
using System.Runtime.CompilerServices;
using System.Runtime.InteropServices;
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
        Assert.Equal(30, CallbackWrapper.TestMultiArgCallback(v => v * 2, 5));
    }

    [Fact]
    public void Callback_WithoutArgumentsOrReturnValue_IsCalledOnce()
    {
        int calls = 0;
        Assert.Equal(-5, CallbackWrapper.TestNoArgs(() => calls++));
        Assert.Equal(1, calls);
    }

    [Fact]
    public void Callback_ReceivesStructByValue()
    {
        // Rust passes `CallbackTestingStruct { x: 1, y: 5 }`.
        Assert.Equal(15, CallbackWrapper.TestCbWithStruct(s => s.X * 10 + s.Y));
    }

    [Fact]
    public void TwoCallbacks_EachRunsItsOwnDelegate()
    {
        // Rust returns `f() + g(5)`.
        Assert.Equal(107, CallbackWrapper.TestMultipleCbArgs(() => 100, v => v + 2));
    }

    [Theory]
    [InlineData(true, 10)]
    [InlineData(false, -10)]
    public void Callback_ReturnsEnumAndStruct(bool flag, int expectedX)
    {
        // Rust sets `y` to 20 when the first callback returns `User`, 30 otherwise,
        // and returns whatever the second callback returns.
        CallbackTestingStruct result = CallbackWrapper.TestEnumAndStructReturnCb(
            flag,
            (seenFlag, offered) => seenFlag ? offered : FFIError.Ffi,
            s => new CallbackTestingStruct { X = s.X, Y = s.Y + 1 });

        Assert.Equal(expectedX, result.X);
        Assert.Equal(flag ? 21 : 31, result.Y);
    }

    [Fact]
    public void Callback_ReceivesUtf8String()
    {
        string? seen = null;
        byte[]? rawBytes = null;
        int len = CallbackWrapper.TestStrCbArg(utf8 =>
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
    }

    [Fact]
    public void NullCallback_Throws()
    {
        Assert.Throws<ArgumentNullException>(() => CallbackWrapper.TestNoArgs(null!));
        Assert.Throws<ArgumentNullException>(() => CallbackWrapper.TestStrCbArg(null!));
        Assert.Throws<ArgumentNullException>(() => SpanCallbackHolder.New(null!));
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
    }

    [Fact]
    public void StoredCallback_RunsOnLaterCalls()
    {
        CallbackHolder holder = CallbackHolder.New(v => v + 1);
        TestGc.DrainFinalizers();
        Assert.Equal(4, holder.Call(3));
        Assert.Equal(8, holder.Call(7));
        GC.KeepAlive(holder);
    }

    [Fact]
    public void StoredMutableCallback_KeepsItsState()
    {
        int total = 0;
        MutableCallbackHolder holder = MutableCallbackHolder.New(v => total += v);
        Assert.Equal(2, holder.Call(2));
        Assert.Equal(5, holder.Call(3));
        GC.KeepAlive(holder);
    }

    [MethodImpl(MethodImplOptions.NoInlining)]
    private static WeakReference CallOnce()
    {
        Captured captured = new Captured();
        CallbackWrapper.TestNoArgs(() => captured.Calls++);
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
        CallbackHolder holder = CallbackHolder.New(v => v + captured.Calls++);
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
}
