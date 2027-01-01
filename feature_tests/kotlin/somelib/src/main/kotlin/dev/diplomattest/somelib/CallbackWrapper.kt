package dev.diplomattest.somelib

import com.sun.jna.Callback
import com.sun.jna.Library
import com.sun.jna.Native
import com.sun.jna.Pointer
import com.sun.jna.Structure

internal interface CallbackWrapperLib: Library {
    fun CallbackWrapper_test_multi_arg_callback(f: Callback_CallbackWrapper_test_multi_arg_callback_diplomatCallback_f_Native, x: Int): Int
    fun CallbackWrapper_test_no_args(h: Callback_CallbackWrapper_test_no_args_diplomatCallback_h_Native): Int
    fun CallbackWrapper_test_cb_with_struct(f: Callback_CallbackWrapper_test_cb_with_struct_diplomatCallback_f_Native): Int
    fun CallbackWrapper_test_multiple_cb_args(f: Callback_CallbackWrapper_test_multiple_cb_args_diplomatCallback_f_Native, g: Callback_CallbackWrapper_test_multiple_cb_args_diplomatCallback_g_Native): Int
    fun CallbackWrapper_test_slice_cb_arg(arg: Slice, f: Callback_CallbackWrapper_test_slice_cb_arg_diplomatCallback_f_Native): Unit
}

internal class CallbackWrapperNative: Structure(), Structure.ByValue {
    @JvmField
    internal var cantBeEmpty: Byte = 0;

    // Define the fields of the struct
    override fun getFieldOrder(): List<String> {
        return listOf("cantBeEmpty")
    }
}




internal class OptionCallbackWrapperNative constructor(): Structure(), Structure.ByValue {
    @JvmField
    internal var value: CallbackWrapperNative = CallbackWrapperNative()

    @JvmField
    internal var isOk: Byte = 0

    // Define the fields of the struct
    override fun getFieldOrder(): List<String> {
        return listOf("value", "isOk")
    }

    internal fun option(): CallbackWrapperNative? {
        if (isOk == 1.toByte()) {
            return value
        } else {
            return null
        }
    }


    constructor(value: CallbackWrapperNative, isOk: Byte): this() {
        this.value = value
        this.isOk = isOk
    }

    companion object {
        internal fun some(value: CallbackWrapperNative): OptionCallbackWrapperNative {
            return OptionCallbackWrapperNative(value, 1)
        }

        internal fun none(): OptionCallbackWrapperNative {
            return OptionCallbackWrapperNative(CallbackWrapperNative(), 0)
        }
    }

}


internal interface Runner_Callback_CallbackWrapper_test_multi_arg_callback_diplomatCallback_f: Callback {
    fun invoke(lang_specific_context: Pointer?, arg0: Int ): Int
}

internal class Callback_CallbackWrapper_test_multi_arg_callback_diplomatCallback_f_Native: Structure(), Structure.ByValue {
    @JvmField
    internal var data_: Pointer = Pointer(0L);
    @JvmField
    internal var run_callback: Runner_Callback_CallbackWrapper_test_multi_arg_callback_diplomatCallback_f
        = object :  Runner_Callback_CallbackWrapper_test_multi_arg_callback_diplomatCallback_f {
                override fun invoke(lang_specific_context: Pointer?, arg0: Int ): Int {
                    throw Exception("Default callback runner -- should be replaced.")
                }
            }
    @JvmField
    internal var destructor: Callback = object : Callback {
        fun invoke(obj_pointer: Pointer) {
            DiplomatJVMRuntime.dropRustCookie(obj_pointer);
        }
    };

    // Define the fields of the struct
    override fun getFieldOrder(): List<String> {
        return listOf("data_", "run_callback", "destructor")
    }
}

// Explicit non-JNA struct wrapper to use as a GC hook; this will wrap the native callback
// so that the global_ref construction is run on a real object instead of the JNA Structure
// passed by-value to native code (which results in a null global_ref as it's not an address).
internal class Callback_CallbackWrapper_test_multi_arg_callback_diplomatCallback_f_holder (
    internal val nativeStruct: Callback_CallbackWrapper_test_multi_arg_callback_diplomatCallback_f_Native) {}

internal class Callback_CallbackWrapper_test_multi_arg_callback_diplomatCallback_f internal constructor (
    internal val nativeStruct: Callback_CallbackWrapper_test_multi_arg_callback_diplomatCallback_f_Native) {
    val data_: Pointer = nativeStruct.data_
    val run_callback: Callback = nativeStruct.run_callback
    val destructor: Callback = nativeStruct.destructor

    companion object {
        val NATIVESIZE: Long = Native.getNativeSize(Callback_CallbackWrapper_test_multi_arg_callback_diplomatCallback_f_Native::class.java).toLong()

        fun fromCallback(cb: (Int)->Int): Callback_CallbackWrapper_test_multi_arg_callback_diplomatCallback_f {
            val callback: Runner_Callback_CallbackWrapper_test_multi_arg_callback_diplomatCallback_f = object :  Runner_Callback_CallbackWrapper_test_multi_arg_callback_diplomatCallback_f {
                override fun invoke(lang_specific_context: Pointer?, arg0: Int ): Int {
                    return cb(arg0);
                }
            }
            val cb_wrap = Callback_CallbackWrapper_test_multi_arg_callback_diplomatCallback_f_Native()
            cb_wrap.run_callback = callback;
            val holder = Callback_CallbackWrapper_test_multi_arg_callback_diplomatCallback_f_holder(cb_wrap)
            cb_wrap.data_ = DiplomatJVMRuntime.buildRustCookie(holder as Object);
            return Callback_CallbackWrapper_test_multi_arg_callback_diplomatCallback_f(cb_wrap)
        }
    }
}
internal interface Runner_Callback_CallbackWrapper_test_no_args_diplomatCallback_h: Callback {
    fun invoke(lang_specific_context: Pointer?): Unit
}

internal class Callback_CallbackWrapper_test_no_args_diplomatCallback_h_Native: Structure(), Structure.ByValue {
    @JvmField
    internal var data_: Pointer = Pointer(0L);
    @JvmField
    internal var run_callback: Runner_Callback_CallbackWrapper_test_no_args_diplomatCallback_h
        = object :  Runner_Callback_CallbackWrapper_test_no_args_diplomatCallback_h {
                override fun invoke(lang_specific_context: Pointer?): Unit {
                    throw Exception("Default callback runner -- should be replaced.")
                }
            }
    @JvmField
    internal var destructor: Callback = object : Callback {
        fun invoke(obj_pointer: Pointer) {
            DiplomatJVMRuntime.dropRustCookie(obj_pointer);
        }
    };

    // Define the fields of the struct
    override fun getFieldOrder(): List<String> {
        return listOf("data_", "run_callback", "destructor")
    }
}

// Explicit non-JNA struct wrapper to use as a GC hook; this will wrap the native callback
// so that the global_ref construction is run on a real object instead of the JNA Structure
// passed by-value to native code (which results in a null global_ref as it's not an address).
internal class Callback_CallbackWrapper_test_no_args_diplomatCallback_h_holder (
    internal val nativeStruct: Callback_CallbackWrapper_test_no_args_diplomatCallback_h_Native) {}

internal class Callback_CallbackWrapper_test_no_args_diplomatCallback_h internal constructor (
    internal val nativeStruct: Callback_CallbackWrapper_test_no_args_diplomatCallback_h_Native) {
    val data_: Pointer = nativeStruct.data_
    val run_callback: Callback = nativeStruct.run_callback
    val destructor: Callback = nativeStruct.destructor

    companion object {
        val NATIVESIZE: Long = Native.getNativeSize(Callback_CallbackWrapper_test_no_args_diplomatCallback_h_Native::class.java).toLong()

        fun fromCallback(cb: ()->Unit): Callback_CallbackWrapper_test_no_args_diplomatCallback_h {
            val callback: Runner_Callback_CallbackWrapper_test_no_args_diplomatCallback_h = object :  Runner_Callback_CallbackWrapper_test_no_args_diplomatCallback_h {
                override fun invoke(lang_specific_context: Pointer?): Unit {
                    return cb();
                }
            }
            val cb_wrap = Callback_CallbackWrapper_test_no_args_diplomatCallback_h_Native()
            cb_wrap.run_callback = callback;
            val holder = Callback_CallbackWrapper_test_no_args_diplomatCallback_h_holder(cb_wrap)
            cb_wrap.data_ = DiplomatJVMRuntime.buildRustCookie(holder as Object);
            return Callback_CallbackWrapper_test_no_args_diplomatCallback_h(cb_wrap)
        }
    }
}
internal interface Runner_Callback_CallbackWrapper_test_cb_with_struct_diplomatCallback_f: Callback {
    fun invoke(lang_specific_context: Pointer?, arg0: CallbackTestingStructNative ): Int
}

internal class Callback_CallbackWrapper_test_cb_with_struct_diplomatCallback_f_Native: Structure(), Structure.ByValue {
    @JvmField
    internal var data_: Pointer = Pointer(0L);
    @JvmField
    internal var run_callback: Runner_Callback_CallbackWrapper_test_cb_with_struct_diplomatCallback_f
        = object :  Runner_Callback_CallbackWrapper_test_cb_with_struct_diplomatCallback_f {
                override fun invoke(lang_specific_context: Pointer?, arg0: CallbackTestingStructNative ): Int {
                    throw Exception("Default callback runner -- should be replaced.")
                }
            }
    @JvmField
    internal var destructor: Callback = object : Callback {
        fun invoke(obj_pointer: Pointer) {
            DiplomatJVMRuntime.dropRustCookie(obj_pointer);
        }
    };

    // Define the fields of the struct
    override fun getFieldOrder(): List<String> {
        return listOf("data_", "run_callback", "destructor")
    }
}

// Explicit non-JNA struct wrapper to use as a GC hook; this will wrap the native callback
// so that the global_ref construction is run on a real object instead of the JNA Structure
// passed by-value to native code (which results in a null global_ref as it's not an address).
internal class Callback_CallbackWrapper_test_cb_with_struct_diplomatCallback_f_holder (
    internal val nativeStruct: Callback_CallbackWrapper_test_cb_with_struct_diplomatCallback_f_Native) {}

internal class Callback_CallbackWrapper_test_cb_with_struct_diplomatCallback_f internal constructor (
    internal val nativeStruct: Callback_CallbackWrapper_test_cb_with_struct_diplomatCallback_f_Native) {
    val data_: Pointer = nativeStruct.data_
    val run_callback: Callback = nativeStruct.run_callback
    val destructor: Callback = nativeStruct.destructor

    companion object {
        val NATIVESIZE: Long = Native.getNativeSize(Callback_CallbackWrapper_test_cb_with_struct_diplomatCallback_f_Native::class.java).toLong()

        fun fromCallback(cb: (CallbackTestingStruct)->Int): Callback_CallbackWrapper_test_cb_with_struct_diplomatCallback_f {
            val callback: Runner_Callback_CallbackWrapper_test_cb_with_struct_diplomatCallback_f = object :  Runner_Callback_CallbackWrapper_test_cb_with_struct_diplomatCallback_f {
                override fun invoke(lang_specific_context: Pointer?, arg0: CallbackTestingStructNative ): Int {
                    return cb(CallbackTestingStruct.fromNative(arg0));
                }
            }
            val cb_wrap = Callback_CallbackWrapper_test_cb_with_struct_diplomatCallback_f_Native()
            cb_wrap.run_callback = callback;
            val holder = Callback_CallbackWrapper_test_cb_with_struct_diplomatCallback_f_holder(cb_wrap)
            cb_wrap.data_ = DiplomatJVMRuntime.buildRustCookie(holder as Object);
            return Callback_CallbackWrapper_test_cb_with_struct_diplomatCallback_f(cb_wrap)
        }
    }
}
internal interface Runner_Callback_CallbackWrapper_test_multiple_cb_args_diplomatCallback_f: Callback {
    fun invoke(lang_specific_context: Pointer?): Int
}

internal class Callback_CallbackWrapper_test_multiple_cb_args_diplomatCallback_f_Native: Structure(), Structure.ByValue {
    @JvmField
    internal var data_: Pointer = Pointer(0L);
    @JvmField
    internal var run_callback: Runner_Callback_CallbackWrapper_test_multiple_cb_args_diplomatCallback_f
        = object :  Runner_Callback_CallbackWrapper_test_multiple_cb_args_diplomatCallback_f {
                override fun invoke(lang_specific_context: Pointer?): Int {
                    throw Exception("Default callback runner -- should be replaced.")
                }
            }
    @JvmField
    internal var destructor: Callback = object : Callback {
        fun invoke(obj_pointer: Pointer) {
            DiplomatJVMRuntime.dropRustCookie(obj_pointer);
        }
    };

    // Define the fields of the struct
    override fun getFieldOrder(): List<String> {
        return listOf("data_", "run_callback", "destructor")
    }
}

// Explicit non-JNA struct wrapper to use as a GC hook; this will wrap the native callback
// so that the global_ref construction is run on a real object instead of the JNA Structure
// passed by-value to native code (which results in a null global_ref as it's not an address).
internal class Callback_CallbackWrapper_test_multiple_cb_args_diplomatCallback_f_holder (
    internal val nativeStruct: Callback_CallbackWrapper_test_multiple_cb_args_diplomatCallback_f_Native) {}

internal class Callback_CallbackWrapper_test_multiple_cb_args_diplomatCallback_f internal constructor (
    internal val nativeStruct: Callback_CallbackWrapper_test_multiple_cb_args_diplomatCallback_f_Native) {
    val data_: Pointer = nativeStruct.data_
    val run_callback: Callback = nativeStruct.run_callback
    val destructor: Callback = nativeStruct.destructor

    companion object {
        val NATIVESIZE: Long = Native.getNativeSize(Callback_CallbackWrapper_test_multiple_cb_args_diplomatCallback_f_Native::class.java).toLong()

        fun fromCallback(cb: ()->Int): Callback_CallbackWrapper_test_multiple_cb_args_diplomatCallback_f {
            val callback: Runner_Callback_CallbackWrapper_test_multiple_cb_args_diplomatCallback_f = object :  Runner_Callback_CallbackWrapper_test_multiple_cb_args_diplomatCallback_f {
                override fun invoke(lang_specific_context: Pointer?): Int {
                    return cb();
                }
            }
            val cb_wrap = Callback_CallbackWrapper_test_multiple_cb_args_diplomatCallback_f_Native()
            cb_wrap.run_callback = callback;
            val holder = Callback_CallbackWrapper_test_multiple_cb_args_diplomatCallback_f_holder(cb_wrap)
            cb_wrap.data_ = DiplomatJVMRuntime.buildRustCookie(holder as Object);
            return Callback_CallbackWrapper_test_multiple_cb_args_diplomatCallback_f(cb_wrap)
        }
    }
}
internal interface Runner_Callback_CallbackWrapper_test_multiple_cb_args_diplomatCallback_g: Callback {
    fun invoke(lang_specific_context: Pointer?, arg0: Int ): Int
}

internal class Callback_CallbackWrapper_test_multiple_cb_args_diplomatCallback_g_Native: Structure(), Structure.ByValue {
    @JvmField
    internal var data_: Pointer = Pointer(0L);
    @JvmField
    internal var run_callback: Runner_Callback_CallbackWrapper_test_multiple_cb_args_diplomatCallback_g
        = object :  Runner_Callback_CallbackWrapper_test_multiple_cb_args_diplomatCallback_g {
                override fun invoke(lang_specific_context: Pointer?, arg0: Int ): Int {
                    throw Exception("Default callback runner -- should be replaced.")
                }
            }
    @JvmField
    internal var destructor: Callback = object : Callback {
        fun invoke(obj_pointer: Pointer) {
            DiplomatJVMRuntime.dropRustCookie(obj_pointer);
        }
    };

    // Define the fields of the struct
    override fun getFieldOrder(): List<String> {
        return listOf("data_", "run_callback", "destructor")
    }
}

// Explicit non-JNA struct wrapper to use as a GC hook; this will wrap the native callback
// so that the global_ref construction is run on a real object instead of the JNA Structure
// passed by-value to native code (which results in a null global_ref as it's not an address).
internal class Callback_CallbackWrapper_test_multiple_cb_args_diplomatCallback_g_holder (
    internal val nativeStruct: Callback_CallbackWrapper_test_multiple_cb_args_diplomatCallback_g_Native) {}

internal class Callback_CallbackWrapper_test_multiple_cb_args_diplomatCallback_g internal constructor (
    internal val nativeStruct: Callback_CallbackWrapper_test_multiple_cb_args_diplomatCallback_g_Native) {
    val data_: Pointer = nativeStruct.data_
    val run_callback: Callback = nativeStruct.run_callback
    val destructor: Callback = nativeStruct.destructor

    companion object {
        val NATIVESIZE: Long = Native.getNativeSize(Callback_CallbackWrapper_test_multiple_cb_args_diplomatCallback_g_Native::class.java).toLong()

        fun fromCallback(cb: (Int)->Int): Callback_CallbackWrapper_test_multiple_cb_args_diplomatCallback_g {
            val callback: Runner_Callback_CallbackWrapper_test_multiple_cb_args_diplomatCallback_g = object :  Runner_Callback_CallbackWrapper_test_multiple_cb_args_diplomatCallback_g {
                override fun invoke(lang_specific_context: Pointer?, arg0: Int ): Int {
                    return cb(arg0);
                }
            }
            val cb_wrap = Callback_CallbackWrapper_test_multiple_cb_args_diplomatCallback_g_Native()
            cb_wrap.run_callback = callback;
            val holder = Callback_CallbackWrapper_test_multiple_cb_args_diplomatCallback_g_holder(cb_wrap)
            cb_wrap.data_ = DiplomatJVMRuntime.buildRustCookie(holder as Object);
            return Callback_CallbackWrapper_test_multiple_cb_args_diplomatCallback_g(cb_wrap)
        }
    }
}
internal interface Runner_Callback_CallbackWrapper_test_slice_cb_arg_diplomatCallback_f: Callback {
    fun invoke(lang_specific_context: Pointer?, arg0: Slice ): Unit
}

internal class Callback_CallbackWrapper_test_slice_cb_arg_diplomatCallback_f_Native: Structure(), Structure.ByValue {
    @JvmField
    internal var data_: Pointer = Pointer(0L);
    @JvmField
    internal var run_callback: Runner_Callback_CallbackWrapper_test_slice_cb_arg_diplomatCallback_f
        = object :  Runner_Callback_CallbackWrapper_test_slice_cb_arg_diplomatCallback_f {
                override fun invoke(lang_specific_context: Pointer?, arg0: Slice ): Unit {
                    throw Exception("Default callback runner -- should be replaced.")
                }
            }
    @JvmField
    internal var destructor: Callback = object : Callback {
        fun invoke(obj_pointer: Pointer) {
            DiplomatJVMRuntime.dropRustCookie(obj_pointer);
        }
    };

    // Define the fields of the struct
    override fun getFieldOrder(): List<String> {
        return listOf("data_", "run_callback", "destructor")
    }
}

// Explicit non-JNA struct wrapper to use as a GC hook; this will wrap the native callback
// so that the global_ref construction is run on a real object instead of the JNA Structure
// passed by-value to native code (which results in a null global_ref as it's not an address).
internal class Callback_CallbackWrapper_test_slice_cb_arg_diplomatCallback_f_holder (
    internal val nativeStruct: Callback_CallbackWrapper_test_slice_cb_arg_diplomatCallback_f_Native) {}

internal class Callback_CallbackWrapper_test_slice_cb_arg_diplomatCallback_f internal constructor (
    internal val nativeStruct: Callback_CallbackWrapper_test_slice_cb_arg_diplomatCallback_f_Native) {
    val data_: Pointer = nativeStruct.data_
    val run_callback: Callback = nativeStruct.run_callback
    val destructor: Callback = nativeStruct.destructor

    companion object {
        val NATIVESIZE: Long = Native.getNativeSize(Callback_CallbackWrapper_test_slice_cb_arg_diplomatCallback_f_Native::class.java).toLong()

        fun fromCallback(cb: (UByteArray)->Unit): Callback_CallbackWrapper_test_slice_cb_arg_diplomatCallback_f {
            val callback: Runner_Callback_CallbackWrapper_test_slice_cb_arg_diplomatCallback_f = object :  Runner_Callback_CallbackWrapper_test_slice_cb_arg_diplomatCallback_f {
                override fun invoke(lang_specific_context: Pointer?, arg0: Slice ): Unit {
                    return cb(PrimitiveArrayTools.getUByteArray(arg0));
                }
            }
            val cb_wrap = Callback_CallbackWrapper_test_slice_cb_arg_diplomatCallback_f_Native()
            cb_wrap.run_callback = callback;
            val holder = Callback_CallbackWrapper_test_slice_cb_arg_diplomatCallback_f_holder(cb_wrap)
            cb_wrap.data_ = DiplomatJVMRuntime.buildRustCookie(holder as Object);
            return Callback_CallbackWrapper_test_slice_cb_arg_diplomatCallback_f(cb_wrap)
        }
    }
}
class CallbackWrapper (var cantBeEmpty: Boolean) {
    companion object {

        internal val libClass: Class<CallbackWrapperLib> = CallbackWrapperLib::class.java
        internal val lib: CallbackWrapperLib = Native.load("diplomat_feature_tests", libClass)
        val NATIVESIZE: Long = Native.getNativeSize(CallbackWrapperNative::class.java).toLong()

        internal fun fromNative(nativeStruct: CallbackWrapperNative): CallbackWrapper {
            val cantBeEmpty: Boolean = nativeStruct.cantBeEmpty > 0

            return CallbackWrapper(cantBeEmpty)
        }

        @JvmStatic
        
        fun testMultiArgCallback(f: (Int)->Int, x: Int): Int {
            
            val returnVal = lib.CallbackWrapper_test_multi_arg_callback(Callback_CallbackWrapper_test_multi_arg_callback_diplomatCallback_f.fromCallback(f).nativeStruct, x);
            return (returnVal)
        }
        @JvmStatic
        
        fun testNoArgs(h: ()->Unit): Int {
            
            val returnVal = lib.CallbackWrapper_test_no_args(Callback_CallbackWrapper_test_no_args_diplomatCallback_h.fromCallback(h).nativeStruct);
            return (returnVal)
        }
        @JvmStatic
        
        fun testCbWithStruct(f: (CallbackTestingStruct)->Int): Int {
            
            val returnVal = lib.CallbackWrapper_test_cb_with_struct(Callback_CallbackWrapper_test_cb_with_struct_diplomatCallback_f.fromCallback(f).nativeStruct);
            return (returnVal)
        }
        @JvmStatic
        
        fun testMultipleCbArgs(f: ()->Int, g: (Int)->Int): Int {
            
            val returnVal = lib.CallbackWrapper_test_multiple_cb_args(Callback_CallbackWrapper_test_multiple_cb_args_diplomatCallback_f.fromCallback(f).nativeStruct, Callback_CallbackWrapper_test_multiple_cb_args_diplomatCallback_g.fromCallback(g).nativeStruct);
            return (returnVal)
        }
        @JvmStatic
        
        fun testSliceCbArg(arg: UByteArray, f: (UByteArray)->Unit): Unit {
            val argSliceMemory = PrimitiveArrayTools.borrow(arg)
            
            try {
                val returnVal = lib.CallbackWrapper_test_slice_cb_arg(argSliceMemory.slice, Callback_CallbackWrapper_test_slice_cb_arg_diplomatCallback_f.fromCallback(f).nativeStruct);
                
            } finally {
                argSliceMemory.close()
            }
        }
    }
    internal fun toNative(): CallbackWrapperNative {
        var native = CallbackWrapperNative()
        native.cantBeEmpty = if (this.cantBeEmpty) 1 else 0
        return native
    }

}