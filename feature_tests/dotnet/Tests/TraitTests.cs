using System;
using System.Runtime.CompilerServices;
using System.Threading;
using System.Threading.Tasks;
using Somelib;
using Xunit;

namespace Somelib.FeatureTests;

public class TraitTests
{
    private sealed class SimpleFallibleTester : FallibleTesterTrait
    {
        public int VoidCalls;
        public Func<uint, uint>? OnResult;

        public void TestVoidTraitFn()
        {
            VoidCalls++;
        }

        public uint TestResultOutput(uint x)
        {
            return OnResult != null ? OnResult(x) : x + 10;
        }
    }

    private sealed class AsyncVoidImplicitImpl : FallibleTesterTrait
    {
        public async void TestVoidTraitFn()
        {
            await Task.Yield();
        }

        public uint TestResultOutput(uint x) => x;
    }

    private sealed class AsyncVoidExplicitImpl : FallibleTesterTrait
    {
        async void FallibleTesterTrait.TestVoidTraitFn()
        {
            await Task.Yield();
        }

        uint FallibleTesterTrait.TestResultOutput(uint x) => x;
    }

    private sealed class ExplicitFallibleTester : FallibleTesterTrait
    {
        public int VoidCalls;

        void FallibleTesterTrait.TestVoidTraitFn() => VoidCalls++;

        uint FallibleTesterTrait.TestResultOutput(uint x) => x + 2;
    }

    private sealed class GenericTraitImpl<T> : FallibleTesterTrait
    {
        public int VoidCalls;

        public void TestVoidTraitFn() => VoidCalls++;

        public uint TestResultOutput(uint x) => x + 1;
    }

    private sealed class AsyncVoidGenericImpl<T> : FallibleTesterTrait
    {
        public async void TestVoidTraitFn()
        {
            await Task.Yield();
        }

        public uint TestResultOutput(uint x) => x;
    }

    private struct ValueTypeTraitImpl : FallibleTesterTrait
    {
        public void TestVoidTraitFn() { }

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

        public void Notify() => NotifyCalls++;

        public int Compute(int x)
        {
            ComputeCalls++;
            return x * 3;
        }

        public TraitEnumStruct OnEnumAndStruct(bool flag, FFIError e, TraitEnumStruct s)
            => new TraitEnumStruct { Flag = !flag, Err = e };

        public FFIError OnEnumReturn() => FFIError.User;
    }

    private sealed class AsyncVoidStoredImpl : StoredDotnetTrait
    {
        public async void Notify()
        {
            await Task.Yield();
        }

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
    public void AsyncVoidTraitOverride_IsRejectedBeforeEnteringRust()
    {
        Assert.Throws<ArgumentException>(() =>
            FallibleTraitWrapper.TestWithTrait(new AsyncVoidImplicitImpl()));
        Assert.Throws<ArgumentException>(() =>
            FallibleTraitWrapper.TestWithTrait(new AsyncVoidExplicitImpl()));
        Assert.Throws<ArgumentException>(() =>
            FallibleTraitWrapper.TestWithTrait(new AsyncVoidGenericImpl<int>()));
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
            DotnetTraitRunner.RunTwoTraits(first, new AsyncVoidStoredImpl(), 5));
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

        public void Notify() => _notify?.Invoke();

        public int Compute(int x) => _compute();
    }
}
