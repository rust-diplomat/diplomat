package dev.diplomattest.somelib;
import com.sun.jna.Callback
import com.sun.jna.Library
import com.sun.jna.Native
import com.sun.jna.Pointer
import com.sun.jna.Structure

internal interface FixedDecimalFormatterLib: Library {
    fun icu4x_FixedDecimalFormatter_destroy_mv1(handle: Pointer)
    fun icu4x_FixedDecimalFormatter_try_new_mv1(locale: Pointer, provider: Pointer, options: FixedDecimalFormatterOptionsNative): ResultPointerUnit
    fun icu4x_FixedDecimalFormatter_format_write_mv1(handle: Pointer, value: Pointer, write: Pointer): Unit
}
/**
 * An  Fixed Decimal Format object, capable of formatting a [FixedDecimal] as a string.
 *
 * See the [Rust documentation for `FixedDecimalFormatter`](https://docs.rs/icu/latest/icu/decimal/struct.FixedDecimalFormatter.html) for more information.
 */
class FixedDecimalFormatter internal constructor (
    internal val handle: Pointer,
    // These ensure that anything that is borrowed is kept alive and not cleaned
    // up by the garbage collector.
    internal val selfEdges: List<Any>,
    internal var owned: Boolean,
)  {

    init {
        if (this.owned) {
            this.registerCleaner()
        }
    }

    private class FixedDecimalFormatterCleaner(val handle: Pointer, val lib: FixedDecimalFormatterLib) : Runnable {
        override fun run() {
            lib.icu4x_FixedDecimalFormatter_destroy_mv1(handle)
        }
    }
    private fun registerCleaner() {
        CLEANER.register(this, FixedDecimalFormatter.FixedDecimalFormatterCleaner(handle, FixedDecimalFormatter.lib));
    }

    companion object {
        internal val libClass: Class<FixedDecimalFormatterLib> = FixedDecimalFormatterLib::class.java
        internal val lib: FixedDecimalFormatterLib = Native.load("diplomat_example", libClass)
        @JvmStatic
        
        /**
         * Creates a new [FixedDecimalFormatter] from locale data.
         *
         * See the [Rust documentation for `try_new`](https://docs.rs/icu/latest/icu/decimal/struct.FixedDecimalFormatter.html#method.try_new) for more information.
         */
        fun tryNew(locale: Locale, provider: DataProvider, options: FixedDecimalFormatterOptions): Result<FixedDecimalFormatter> {
            
            try {
                val returnVal = lib.icu4x_FixedDecimalFormatter_try_new_mv1(locale.handle, provider.handle, options.toNative());
                val nativeOkVal = returnVal.getNativeOk();
                if (nativeOkVal != null) {
                    val selfEdges: List<Any> = listOf()
                    val handle = nativeOkVal 
                    val returnOpaque = FixedDecimalFormatter(handle, selfEdges, true)
                    return returnOpaque.ok()
                } else {
                    return UnitError().err()
                }
            } finally {
                java.lang.ref.Reference.reachabilityFence(locale)
                java.lang.ref.Reference.reachabilityFence(provider)
                java.lang.ref.Reference.reachabilityFence(options)
            }
        }
    }
    
    /**
     * Formats a [FixedDecimal] to a string.
     *
     * See the [Rust documentation for `format`](https://docs.rs/icu/latest/icu/decimal/struct.FixedDecimalFormatter.html#method.format) for more information.
     */
    fun formatWrite(value: FixedDecimal): String {
        val write = DW.lib.diplomat_buffer_write_create(0)
        try {
            val returnVal = lib.icu4x_FixedDecimalFormatter_format_write_mv1(handle, value.handle, write);
            
            val returnString = DW.writeToString(write)
            return returnString
        } finally {
            java.lang.ref.Reference.reachabilityFence(this)
            java.lang.ref.Reference.reachabilityFence(value)
        }
    }

}