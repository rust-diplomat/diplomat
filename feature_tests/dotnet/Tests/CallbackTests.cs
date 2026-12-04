using System;
using System.Runtime.CompilerServices;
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
        int len = CallbackWrapper.TestStrCbArgFallible(s =>
        {
            seen = s;
            return s.Length;
        });

        Assert.Equal("bananna", seen);
        Assert.Equal(7, len);
    }

    [Fact]
    public void Callback_ReceivesBorrowedOpaque_AndInvalidatesItAfterReturn()
    {
        using CallbackBuffer buf = CallbackBuffer.New("Bananna");
        CallbackBuffer? escaped = null;

        CallbackWrapper.TestDisposableOpaqueCbArg(op =>
        {
            escaped = op;
            op.Set("split");
        }, buf);

        Assert.Equal("split", buf.Get());
        Assert.NotNull(escaped);
        Assert.Throws<ObjectDisposedException>(() => _ = escaped!.Get());

        // Disposing the borrowed view inside the callback is idempotent with the
        // invoker's finally cleanup and does not free Rust's buffer.
        CallbackWrapper.TestDisposableOpaqueCbArg(op =>
        {
            op.Set("updated");
            op.Dispose();
        }, buf);

        Assert.Equal("updated", buf.Get());
    }

    [Fact]
    public void Callback_BorrowedOpaque_RejectsCrossThreadUse()
    {
        using CallbackBuffer buf = CallbackBuffer.New("initial");
        Exception? backgroundError = null;

        CallbackWrapper.TestDisposableOpaqueCbArg(op =>
        {
            var thread = new System.Threading.Thread(() =>
            {
                try
                {
                    op.Set("from-other-thread");
                }
                catch (Exception ex)
                {
                    backgroundError = ex;
                }
            });
            thread.Start();
            thread.Join();
        }, buf);

        Assert.IsType<InvalidOperationException>(backgroundError);
        Assert.Equal("initial", buf.Get());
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
        // must not leak into any later call on the same thread.
        Assert.Equal(
            FFIError.Ffi,
            CallbackWrapper.TestFfiErrorAsOk(() => throw new InvalidOperationException("stale")));

        FFIErrorException clean = Assert.Throws<FFIErrorException>(() =>
            CallbackWrapper.TestFfiError(() => throw new FFIErrorException(FFIError.Ffi)));
        Assert.Equal(FFIError.Ffi, clean.Inner);
        Assert.Null(clean.InnerException);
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
    public void Callback_CopiesAllSliceAndStringTypes_IncludingEmpty_AndReturnsBool()
    {
        bool nonEmpty = CallbackWrapper.TestSlicesCb(false, (u8s, u16s, u32s, utf8, rawUtf8, utf16) =>
        {
            Assert.Equal(new byte[] { 1, 2, 255 }, u8s);
            Assert.Equal(new ushort[] { 10, 65535 }, u16s);
            Assert.Equal(new uint[] { 100, 0xDEAD_BEEFu }, u32s);
            Assert.Equal("hello", utf8);
            Assert.Equal(new byte[] { 0xFF, 0x00, (byte)'r', (byte)'a', (byte)'w' }, rawUtf8);
            Assert.Equal("hi😀", utf16);
            return true;
        });
        Assert.True(nonEmpty);

        bool empty = CallbackWrapper.TestSlicesCb(true, (u8s, u16s, u32s, utf8, rawUtf8, utf16) =>
        {
            Assert.Empty(u8s);
            Assert.Empty(u16s);
            Assert.Empty(u32s);
            Assert.Equal(string.Empty, utf8);
            Assert.Empty(rawUtf8);
            Assert.Equal(string.Empty, utf16);
            return false;
        });
        Assert.False(empty);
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
    }

    [Fact]
    public void Callback_ReceivesOwnedAndOptionalOwnedOpaques_AndTransfersOwnership()
    {
        CallbackBuffer? keptFirst = null;
        CallbackBuffer? keptSecond = null;

        CallbackWrapper.TestOwnedOpaqueCb(true, (tag, first, second) =>
        {
            Assert.Equal("tag", tag);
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
            Assert.Equal("tag", tag);
            Assert.Null(second);
            keptOnly = first;
        });

        using (keptOnly)
        {
            Assert.NotNull(keptOnly);
            Assert.Equal("owned-first", keptOnly!.Get());
        }
    }

    [Fact]
    public void Callback_SharedBorrowedOpaque_RejectsMutation_AndHandlesNullOptional()
    {
        using CallbackBuffer buf = CallbackBuffer.New("readonly");
        CallbackBuffer? escapedPrimary = null;
        CallbackBuffer? escapedOptional = null;

        CallbackWrapper.TestSharedAndOptOpaqueCb(true, buf, (primary, opt) =>
        {
            escapedPrimary = primary;
            escapedOptional = opt;
            Assert.Equal("readonly", primary.Get());
            Assert.NotNull(opt);
            Assert.Equal("readonly", opt!.Get());
        });

        Assert.Throws<ObjectDisposedException>(() => _ = escapedPrimary!.Get());
        Assert.Throws<ObjectDisposedException>(() => _ = escapedOptional!.Get());

        // Null Option<&CallbackBuffer> must succeed cleanly through try/finally.
        CallbackWrapper.TestSharedAndOptOpaqueCb(false, buf, (primary, opt) =>
        {
            Assert.Equal("readonly", primary.Get());
            Assert.Null(opt);
        });

        // Attempting &mut self on a shared &CallbackBuffer throws InvalidOperationException,
        // which is surfaced as FFIError.Ffi with the InvalidOperationException attached.
        FFIErrorException ex = Assert.Throws<FFIErrorException>(() =>
            CallbackWrapper.TestSharedAndOptOpaqueCb(false, buf, (primary, _) => primary.Set("nope")));
        Assert.Equal(FFIError.Ffi, ex.Inner);
        Assert.IsType<InvalidOperationException>(ex.InnerException);
        Assert.Equal("readonly", buf.Get());
    }

    [Fact]
    public void Callback_BorrowedOpaque_InvalidatesEvenOnThrow_AndBlocksOuterReentry()
    {
        using CallbackBuffer buf = CallbackBuffer.New("start");
        CallbackBuffer? escaped = null;

        FFIErrorException thrown = Assert.Throws<FFIErrorException>(() =>
            CallbackWrapper.TestMutOpaqueCbFallible(buf, op =>
            {
                escaped = op;
                op.Set("before-throw");
                throw new InvalidOperationException("abort");
            }));
        Assert.Equal(FFIError.Ffi, thrown.Inner);
        Assert.IsType<InvalidOperationException>(thrown.InnerException);
        Assert.Equal("before-throw", buf.Get());
        Assert.NotNull(escaped);
        Assert.Throws<ObjectDisposedException>(() => _ = escaped!.Get());

        // Touching the outer `buf` while Rust holds its exclusive borrow must fail with
        // InvalidOperationException (turned into FFIError.Ffi) instead of aliasing &mut.
        FFIErrorException reentry = Assert.Throws<FFIErrorException>(() =>
            CallbackWrapper.TestMutOpaqueCbFallible(buf, _ => buf.Set("aliased")));
        Assert.Equal(FFIError.Ffi, reentry.Inner);
        Assert.IsType<InvalidOperationException>(reentry.InnerException);
        Assert.Equal("before-throw", buf.Get());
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
