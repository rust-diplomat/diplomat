using System;
using System.Runtime.CompilerServices;
using System.Threading;
using Somelib.Diplomat;
using Xunit;

namespace Somelib.FeatureTests;

public class TraitTests
{
    private sealed class SimpleFallibleTester : FallibleTesterTrait
    {
        public int VoidCalls;
        public Func<uint, uint>? OnResult;

        public DiplomatVoid TestVoidTraitFn()
        {
            VoidCalls++;
            return default;
        }

        public uint TestResultOutput(uint x)
        {
            return OnResult != null ? OnResult(x) : x + 10;
        }
    }

    private sealed class ExplicitFallibleTester : FallibleTesterTrait
    {
        public int VoidCalls;

        DiplomatVoid FallibleTesterTrait.TestVoidTraitFn()
        {
            VoidCalls++;
            return default;
        }

        uint FallibleTesterTrait.TestResultOutput(uint x) => x + 2;
    }

    private sealed class GenericTraitImpl<T> : FallibleTesterTrait
    {
        public int VoidCalls;

        public DiplomatVoid TestVoidTraitFn()
        {
            VoidCalls++;
            return default;
        }

        public uint TestResultOutput(uint x) => x + 1;
    }

    private struct ValueTypeTraitImpl : FallibleTesterTrait
    {
        public DiplomatVoid TestVoidTraitFn() => default;

        public uint TestResultOutput(uint x) => x;
    }

    private sealed class BasicImpl : DotnetBasicTrait
    {
        public Func<bool, FFIError, TraitEnumStruct, TraitEnumStruct>? OnEnumAndStructFn;
        public Func<FFIError>? OnEnumReturnFn;

        public TraitEnumStruct OnEnumAndStruct(bool flag, FFIError e, TraitEnumStruct s)
            => OnEnumAndStructFn?.Invoke(flag, e, s) ?? s;

        public FFIError OnEnumReturn()
            => OnEnumReturnFn?.Invoke() ?? FFIError.User;
    }

    private sealed class CountingStoredImpl : StoredDotnetTrait, DotnetBasicTrait
    {
        public int NotifyCalls;
        public int ComputeCalls;

        public DiplomatVoid Notify()
        {
            NotifyCalls++;
            return default;
        }

        public int Compute(int x)
        {
            ComputeCalls++;
            return x * 3;
        }

        public TraitEnumStruct OnEnumAndStruct(bool flag, FFIError e, TraitEnumStruct s)
            => new TraitEnumStruct { Flag = !flag, Err = e };

        public FFIError OnEnumReturn() => FFIError.User;
    }

    private struct ValueTypeStoredImpl : StoredDotnetTrait
    {
        public DiplomatVoid Notify() => default;

        public int Compute(int x) => x;
    }

    [Fact]
    public void FallibleTesterTrait_BasicDispatchAndErrors()
    {
        var voidImpl = new SimpleFallibleTester();
        FallibleTraitWrapper.TestWithTrait(voidImpl);
        Assert.Equal(1, voidImpl.VoidCalls);

        Assert.Equal(17u, FallibleTraitWrapper.TestResultOutput(new SimpleFallibleTester(), 7));

        // Closed generic and explicit interface implementations pass GetInterfaceMap.
        var genericImpl = new GenericTraitImpl<string>();
        FallibleTraitWrapper.TestWithTrait(genericImpl);
        Assert.Equal(1, genericImpl.VoidCalls);
        Assert.Equal(8u, FallibleTraitWrapper.TestResultOutput(genericImpl, 7));

        var explicitImpl = new ExplicitFallibleTester();
        FallibleTraitWrapper.TestWithTrait(explicitImpl);
        Assert.Equal(1, explicitImpl.VoidCalls);
        Assert.Equal(9u, FallibleTraitWrapper.TestResultOutput(explicitImpl, 7));

        // Expected business error propagates exact enum variant.
        var userErrImpl = new SimpleFallibleTester
        {
            OnResult = _ => throw new FFIErrorException(FFIError.User),
        };
        FFIErrorException userEx = Assert.Throws<FFIErrorException>(() =>
            FallibleTraitWrapper.TestResultOutput(userErrImpl, 1));
        Assert.Equal(FFIError.User, userEx.Inner);
        Assert.Null(userEx.InnerException);

        // Unexpected exception becomes FFIError.Ffi without crashing or smuggling InnerException.
        var boomImpl = new SimpleFallibleTester
        {
            OnResult = _ => throw new ArgumentException("trait-boom"),
        };
        FFIErrorException boomEx = Assert.Throws<FFIErrorException>(() =>
            FallibleTraitWrapper.TestResultOutput(boomImpl, 1));
        Assert.Equal(FFIError.Ffi, boomEx.Inner);
        Assert.Null(boomEx.InnerException);

        // Null and value-type implementations are rejected up front.
        Assert.Throws<ArgumentNullException>(() => FallibleTraitWrapper.TestWithTrait(null!));
        Assert.Throws<ArgumentException>(() => FallibleTraitWrapper.TestWithTrait(new ValueTypeTraitImpl()));
    }

    [Fact]
    public void Trait_EnumStructAndInvalidDiscriminants()
    {
        bool seenParamFlag = false;
        FFIError seenErr = default;
        bool seenStructFlag = false;
        FFIError seenStructErr = default;
        TraitEnumStruct res = DotnetTraitRunner.RunEnumAndStruct(
            new BasicImpl
            {
                OnEnumAndStructFn = (flag, e, s) =>
                {
                    seenParamFlag = flag;
                    seenErr = e;
                    seenStructFlag = s.Flag;
                    seenStructErr = s.Err;
                    return new TraitEnumStruct { Flag = false, Err = FFIError.Ffi };
                },
            },
            true);
        Assert.True(seenParamFlag);
        Assert.Equal(FFIError.User, seenErr);
        Assert.True(seenStructFlag);
        Assert.Equal(FFIError.User, seenStructErr);
        Assert.False(res.Flag);
        Assert.Equal(FFIError.Ffi, res.Err);

        // Also exercise false across the direct [MarshalAs(UnmanagedType.U1)] bool param.
        bool seenFalseFlag = true;
        TraitEnumStruct resFalse = DotnetTraitRunner.RunEnumAndStruct(
            new BasicImpl
            {
                OnEnumAndStructFn = (flag, _, _) =>
                {
                    seenFalseFlag = flag;
                    return new TraitEnumStruct { Flag = true, Err = FFIError.User };
                },
            },
            false);
        Assert.False(seenFalseFlag);
        Assert.True(resFalse.Flag);

        Assert.Equal(
            FFIError.User,
            DotnetTraitRunner.RunEnumReturn(new BasicImpl { OnEnumReturnFn = () => FFIError.User }));

        // Invalid enum values in Ok(Enum), Ok(Struct), and Err(FFIErrorException) become FFIError.Ffi.
        FFIErrorException badOkEnum = Assert.Throws<FFIErrorException>(() =>
            DotnetTraitRunner.RunEnumReturn(new BasicImpl { OnEnumReturnFn = () => (FFIError)999 }));
        Assert.Equal(FFIError.Ffi, badOkEnum.Inner);

        FFIErrorException badStructEnum = Assert.Throws<FFIErrorException>(() =>
            DotnetTraitRunner.RunEnumAndStruct(
                new BasicImpl
                {
                    OnEnumAndStructFn = (_, _, _) => new TraitEnumStruct { Flag = true, Err = (FFIError)999 },
                },
                true));
        Assert.Equal(FFIError.Ffi, badStructEnum.Inner);

        FFIErrorException badErrEnum = Assert.Throws<FFIErrorException>(() =>
            DotnetTraitRunner.RunEnumReturn(new BasicImpl
            {
                OnEnumReturnFn = () => throw new FFIErrorException((FFIError)999),
            }));
        Assert.Equal(FFIError.Ffi, badErrEnum.Inner);
    }

    [Fact]
    public void Trait_InterfaceSupportsMultiImplementationAndInstanceReuse()
    {
        var shared = new CountingStoredImpl();

        // One class implements two traits and can be passed twice safely (distinct GCHandles).
        Assert.Equal(60, DotnetTraitRunner.RunTwoTraits(shared, shared, 10));
        Assert.Equal(2, shared.NotifyCalls);
        Assert.Equal(2, shared.ComputeCalls);

        // Same instance can also be used via the second trait interface and directly from C#.
        TraitEnumStruct toggled = DotnetTraitRunner.RunEnumAndStruct(shared, true);
        Assert.False(toggled.Flag);
        Assert.Equal(FFIError.User, toggled.Err);
        Assert.Equal(15, shared.Compute(5));
        Assert.Equal(3, shared.ComputeCalls);
    }

    [MethodImpl(MethodImplOptions.NoInlining)]
    private static WeakReference CallTransientTrait()
    {
        var impl = new SimpleFallibleTester();
        FallibleTraitWrapper.TestWithTrait(impl);
        return new WeakReference(impl);
    }

    [Fact]
    public void TransientTrait_IsCollectedAfterCallReturns()
    {
        WeakReference weak = CallTransientTrait();
        TestGc.ForceUntil(() => !weak.IsAlive);
        Assert.False(weak.IsAlive);
    }

    [MethodImpl(MethodImplOptions.NoInlining)]
    private static (StoredTraitHolder, WeakReference) CreateStoredHolder()
    {
        var impl = new CountingStoredImpl();
        StoredTraitHolder holder = StoredTraitHolder.New(impl);
        return (holder, new WeakReference(impl));
    }

    [MethodImpl(MethodImplOptions.NoInlining)]
    private static WeakReference UseStoredHolderThenDrop()
    {
        (StoredTraitHolder holder, WeakReference weak) = CreateStoredHolder();
        TestGc.DrainFinalizers();
        Assert.True(weak.IsAlive);
        Assert.Equal(21, holder.CallCompute(7));
        Assert.Equal(30, holder.CallCompute(10));
        GC.KeepAlive(holder);
        return weak;
    }

    [Fact]
    public void StoredTrait_LivesAsLongAsHolder_AndRejectsCrossThreadInvocation()
    {
        WeakReference weak = UseStoredHolderThenDrop();
        TestGc.ForceUntil(() => !weak.IsAlive);
        Assert.False(weak.IsAlive);

        var impl = new CountingStoredImpl();
        StoredTraitHolder holder = StoredTraitHolder.New(impl);
        Assert.Equal(12, holder.CallCompute(4));
        Assert.Equal(1, impl.ComputeCalls);

        Exception? workerEx = null;
        var thread = new Thread(() =>
        {
            try
            {
                holder.CallCompute(5);
            }
            catch (Exception ex)
            {
                workerEx = ex;
            }
        });
        thread.Start();
        thread.Join();

        FFIErrorException ffiEx = Assert.IsType<FFIErrorException>(workerEx);
        Assert.Equal(FFIError.Ffi, ffiEx.Inner);
        // The C# implementation must never have run on the wrong thread.
        Assert.Equal(1, impl.ComputeCalls);
        GC.KeepAlive(holder);
    }

    [MethodImpl(MethodImplOptions.NoInlining)]
    private static WeakReference CreateFirstThenFailSecondTrait()
    {
        var first = new CountingStoredImpl();
        Assert.Throws<ArgumentException>(() =>
            DotnetTraitRunner.RunTwoTraits(first, new ValueTypeStoredImpl(), 5));
        Assert.Equal(0, first.NotifyCalls);
        return new WeakReference(first);
    }

    [Fact]
    public void MultipleTraits_RollbackFreesFirstHandleWhenSecondFails()
    {
        WeakReference weak = CreateFirstThenFailSecondTrait();
        TestGc.ForceUntil(() => !weak.IsAlive);
        Assert.False(weak.IsAlive);
    }

    [Fact]
    public void Trait_WithDiplomatWrite_ReturnsStringAndPropagatesErrors()
    {
        Assert.Equal("trait=21", DotnetTraitRunner.WriteWithTrait(new CountingStoredImpl(), 7));

        FFIErrorException userErr = Assert.Throws<FFIErrorException>(() =>
            DotnetTraitRunner.WriteWithTrait(
                new ThrowingStoredImpl(() => throw new FFIErrorException(FFIError.User)),
                7));
        Assert.Equal(FFIError.User, userErr.Inner);

        FFIErrorException unexpected = Assert.Throws<FFIErrorException>(() =>
            DotnetTraitRunner.WriteWithTrait(
                new ThrowingStoredImpl(() => throw new InvalidOperationException("write-trait-boom")),
                7));
        Assert.Equal(FFIError.Ffi, unexpected.Inner);
    }

    [Fact]
    public void VoidTraitMethod_PropagatesExpectedAndUnexpectedErrors()
    {
        var second = new CountingStoredImpl();
        FFIErrorException userErr = Assert.Throws<FFIErrorException>(() =>
            DotnetTraitRunner.RunTwoTraits(
                new ThrowingStoredImpl(() => 0, () => throw new FFIErrorException(FFIError.User)),
                second,
                1));
        Assert.Equal(FFIError.User, userErr.Inner);
        Assert.Null(userErr.InnerException);
        Assert.Equal(0, second.NotifyCalls);

        FFIErrorException unexpected = Assert.Throws<FFIErrorException>(() =>
            DotnetTraitRunner.RunTwoTraits(
                new ThrowingStoredImpl(() => 0, () => throw new InvalidOperationException("void-boom")),
                second,
                1));
        Assert.Equal(FFIError.Ffi, unexpected.Inner);
        Assert.Null(unexpected.InnerException);
        Assert.Equal(0, second.NotifyCalls);
    }

    private sealed class ThrowingStoredImpl : StoredDotnetTrait
    {
        private readonly Func<int> _compute;
        private readonly Action? _notify;

        public ThrowingStoredImpl(Func<int> compute, Action? notify = null)
        {
            _compute = compute;
            _notify = notify;
        }

        public DiplomatVoid Notify()
        {
            _notify?.Invoke();
            return default;
        }

        public int Compute(int x) => _compute();
    }

    private sealed class RecordingSliceTrait : DotnetSliceTrait
    {
        public byte[]? U8s;
        public ushort[]? U16s;
        public uint[]? U32s;
        public byte[]? Utf8Bytes;
        public int Utf8ByteLength;
        public bool Utf8IsEmpty;
        public string? Text;
        public byte[]? RawUtf8;
        public string? RawUtf16;
        public string? VoidText;
        public byte[]? VoidBytes;
        public int SlicesCalls;
        public Action? OnVoidAction;

        public bool OnSlices(
            ReadOnlySpan<byte> u8s,
            ReadOnlySpan<ushort> u16s,
            ReadOnlySpan<uint> u32s,
            DiplomatUtf8Span text,
            ReadOnlySpan<byte> rawUtf8,
            ReadOnlySpan<char> rawUtf16)
        {
            SlicesCalls++;
            U8s = u8s.ToArray();
            U16s = u16s.ToArray();
            U32s = u32s.ToArray();
            Utf8Bytes = text.Bytes.ToArray();
            Utf8ByteLength = text.ByteLength;
            Utf8IsEmpty = text.IsEmpty;
            Text = text.ToString();
            RawUtf8 = rawUtf8.ToArray();
            RawUtf16 = rawUtf16.ToString();
            return !text.IsEmpty;
        }

        public DiplomatVoid OnVoidSpan(DiplomatUtf8Span text, ReadOnlySpan<byte> bytes)
        {
            VoidText = text.ToString();
            VoidBytes = bytes.ToArray();
            OnVoidAction?.Invoke();
            return default;
        }
    }

    [Fact]
    public void Trait_ZeroCopyStringAndSliceParams_NonEmptyAndEmpty()
    {
        var nonEmpty = new RecordingSliceTrait();
        Assert.True(DotnetTraitRunner.RunSlicesTrait(nonEmpty, empty: false));
        Assert.Equal("hello", nonEmpty.VoidText);
        Assert.Equal(new byte[] { 9, 8, 7 }, nonEmpty.VoidBytes);
        Assert.Equal(new byte[] { 1, 2, 255 }, nonEmpty.U8s);
        Assert.Equal(new ushort[] { 10, 65535 }, nonEmpty.U16s);
        Assert.Equal(new uint[] { 100, 0xDEAD_BEEFu }, nonEmpty.U32s);
        Assert.Equal("你好😀", nonEmpty.Text);
        Assert.Equal(System.Text.Encoding.UTF8.GetBytes("你好😀"), nonEmpty.Utf8Bytes);
        Assert.Equal(10, nonEmpty.Utf8ByteLength);
        Assert.False(nonEmpty.Utf8IsEmpty);
        Assert.Equal(new byte[] { 0xff, 0x00, (byte)'r', (byte)'a', (byte)'w' }, nonEmpty.RawUtf8);
        Assert.Equal("hi😀", nonEmpty.RawUtf16);

        var empty = new RecordingSliceTrait();
        Assert.False(DotnetTraitRunner.RunSlicesTrait(empty, empty: true));
        Assert.Equal(string.Empty, empty.VoidText);
        Assert.Empty(empty.VoidBytes!);
        Assert.Empty(empty.U8s!);
        Assert.Empty(empty.U16s!);
        Assert.Empty(empty.U32s!);
        Assert.Equal(string.Empty, empty.Text);
        Assert.Empty(empty.Utf8Bytes!);
        Assert.Equal(0, empty.Utf8ByteLength);
        Assert.True(empty.Utf8IsEmpty);
        Assert.Empty(empty.RawUtf8!);
        Assert.Equal(string.Empty, empty.RawUtf16);
    }

    [Fact]
    public void Trait_ZeroCopySpanVoidMethod_PropagatesErrors()
    {
        var userErrImpl = new RecordingSliceTrait
        {
            OnVoidAction = () => throw new FFIErrorException(FFIError.User),
        };
        FFIErrorException userErr = Assert.Throws<FFIErrorException>(() =>
            DotnetTraitRunner.RunSlicesTrait(userErrImpl, empty: false));
        Assert.Equal(FFIError.User, userErr.Inner);
        Assert.Equal(0, userErrImpl.SlicesCalls);

        var boomImpl = new RecordingSliceTrait
        {
            OnVoidAction = () => throw new InvalidOperationException("span-void-boom"),
        };
        FFIErrorException boom = Assert.Throws<FFIErrorException>(() =>
            DotnetTraitRunner.RunSlicesTrait(boomImpl, empty: false));
        Assert.Equal(FFIError.Ffi, boom.Inner);
        Assert.Equal(0, boomImpl.SlicesCalls);
    }

    private sealed class OwnedOpaqueTraitImpl : DotnetOwnedOpaqueTrait
    {
        public string? LastLabel;
        public int Calls;
        public Func<TraitOwnedProbe, int>? OnSingleFn;
        public Func<TraitOwnedProbe, TraitOwnedProbe?, int>? OnMixedFn;

        public int OnSingle(TraitOwnedProbe item)
        {
            Calls++;
            return OnSingleFn?.Invoke(item) ?? item.Tag();
        }

        public int OnMixed(DiplomatUtf8Span label, TraitOwnedProbe first, TraitOwnedProbe? second)
        {
            Calls++;
            LastLabel = label.ToString();
            return OnMixedFn?.Invoke(first, second) ?? (first.Tag() + (second?.Tag() ?? 0));
        }
    }

    [MethodImpl(MethodImplOptions.NoInlining)]
    private static (int SingleResult, int BothResult, int NoneResult, string? Label, TraitOwnedProbe Retained) RunOwnedOpaqueCases()
    {
        var impl = new OwnedOpaqueTraitImpl();
        int single = DotnetTraitRunner.RunOwnedOpaqueSingle(impl);
        int both = DotnetTraitRunner.RunOwnedOpaqueMixed(impl, withSecond: true);
        TraitOwnedProbe? retained = null;
        var retainImpl = new OwnedOpaqueTraitImpl
        {
            OnMixedFn = (first, second) =>
            {
                retained = first;
                return first.Tag() + (second?.Tag() ?? 0);
            },
        };
        int none = DotnetTraitRunner.RunOwnedOpaqueMixed(retainImpl, withSecond: false);
        return (single, both, none, impl.LastLabel, retained!);
    }

    [MethodImpl(MethodImplOptions.NoInlining)]
    private static void RunThrowingOwnedOpaqueCase()
    {
        var userErrImpl = new OwnedOpaqueTraitImpl
        {
            OnMixedFn = (_, _) => throw new FFIErrorException(FFIError.User),
        };
        FFIErrorException userEx = Assert.Throws<FFIErrorException>(() =>
            DotnetTraitRunner.RunOwnedOpaqueMixed(userErrImpl, withSecond: true));
        Assert.Equal(FFIError.User, userEx.Inner);

        var boomImpl = new OwnedOpaqueTraitImpl
        {
            OnSingleFn = _ => throw new InvalidOperationException("owned-opaque-boom"),
        };
        FFIErrorException boomEx = Assert.Throws<FFIErrorException>(() =>
            DotnetTraitRunner.RunOwnedOpaqueSingle(boomImpl));
        Assert.Equal(FFIError.Ffi, boomEx.Inner);
    }

    [MethodImpl(MethodImplOptions.NoInlining)]
    private static void VerifyRetainedOwnedOpaqueProbe()
    {
        var (single, both, none, label, retained) = RunOwnedOpaqueCases();
        Assert.Equal(42, single);
        Assert.Equal(42, both);
        Assert.Equal(7, none);
        Assert.Equal("owned", label);

        // The retained probe stays alive past the trait call while unretained ones are collected.
        TestGc.ForceUntil(() => TraitOwnedProbe.LiveCount() == 1);
        Assert.Equal((nuint)1, TraitOwnedProbe.LiveCount());
        Assert.Equal(7, retained.Tag());
        GC.KeepAlive(retained);
    }

    [Fact]
    public void Trait_OwnedOpaqueParams_TransferOwnershipAndDropCleanly()
    {
        TestGc.ForceUntil(() => TraitOwnedProbe.LiveCount() == 0);
        Assert.Equal((nuint)0, TraitOwnedProbe.LiveCount());

        VerifyRetainedOwnedOpaqueProbe();
        TestGc.ForceUntil(() => TraitOwnedProbe.LiveCount() == 0);
        Assert.Equal((nuint)0, TraitOwnedProbe.LiveCount());

        // Throwing inside the trait after receiving owned opaques must not leak them.
        RunThrowingOwnedOpaqueCase();
        TestGc.ForceUntil(() => TraitOwnedProbe.LiveCount() == 0);
        Assert.Equal((nuint)0, TraitOwnedProbe.LiveCount());
    }

    [Fact]
    public void StoredTrait_OwnedOpaqueParams_WrongThreadDestroysImmediatelyWithoutLeak()
    {
        TestGc.ForceUntil(() => TraitOwnedProbe.LiveCount() == 0);

        var impl = new OwnedOpaqueTraitImpl();
        var holder = StoredOwnedOpaqueTraitHolder.New(impl);
        Assert.Equal(35, holder.CallMixed(withSecond: true));
        Assert.Equal(1, impl.Calls);
        TestGc.ForceUntil(() => TraitOwnedProbe.LiveCount() == 0);

        Exception? crossThreadCaught = null;
        nuint liveRightAfterCrossThreadCall = 999;
        var worker = new Thread(() =>
        {
            try
            {
                holder.CallMixed(withSecond: true);
            }
            catch (Exception ex)
            {
                crossThreadCaught = ex;
            }
            liveRightAfterCrossThreadCall = TraitOwnedProbe.LiveCount();
        });
        worker.Start();
        worker.Join();

        FFIErrorException crossThreadEx = Assert.IsType<FFIErrorException>(crossThreadCaught);
        Assert.Equal(FFIError.Ffi, crossThreadEx.Inner);
        // C# method did not run, and both Box<TraitOwnedProbe> were destroyed immediately before GC.
        Assert.Equal(1, impl.Calls);
        Assert.Equal((nuint)0, liveRightAfterCrossThreadCall);
        GC.KeepAlive(holder);
    }

    [Fact]
    public void PolledSession_TransientTraitAndCallbackCoexistWithByteSlices()
    {
        var session = DotnetPolledSession.New();

        Assert.Equal((nuint)3, session.SubmitBytes(new byte[] { 10, 20, 30 }));
        var copy = new byte[4];
        Assert.Equal((nuint)3, session.CopyInto(copy));
        Assert.Equal(new byte[] { 10, 20, 30, 0 }, copy);

        // Transient non-'static trait polls and drains pending bytes (10 + 20 + 30 = 60; * 3 = 180).
        var handler = new CountingStoredImpl();
        Assert.Equal(180, session.PollEvents(handler));
        Assert.Equal(1, handler.NotifyCalls);
        Assert.Equal(1, handler.ComputeCalls);

        // Submit more bytes and drain via a transient non-'static callback.
        Assert.Equal((nuint)2, session.SubmitBytes(new byte[] { 4, 5 }));
        Assert.Equal(19, session.PollCallback(sum => sum + 10));

        // Errors from transient trait/callback propagate cleanly and leave session usable.
        Assert.Equal((nuint)1, session.SubmitBytes(new byte[] { 7 }));
        FFIErrorException userErr = Assert.Throws<FFIErrorException>(() =>
            session.PollEvents(new ThrowingStoredImpl(() => throw new FFIErrorException(FFIError.User))));
        Assert.Equal(FFIError.User, userErr.Inner);

        FFIErrorException cbErr = Assert.Throws<FFIErrorException>(() =>
            session.PollCallback(_ => throw new InvalidOperationException("poll-cb-boom")));
        Assert.Equal(FFIError.Ffi, cbErr.Inner);

        // Pending bytes were not cleared on error, so a follow-up poll still sees 7.
        Assert.Equal(21, session.PollEvents(handler));
        GC.KeepAlive(session);
    }
}
