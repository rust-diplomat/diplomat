package dev.diplomattest.somelib;
import com.sun.jna.Callback
import com.sun.jna.Library
import com.sun.jna.Native
import com.sun.jna.Pointer
import com.sun.jna.Structure

internal interface FixedDecimalLib: Library {
    fun icu4x_FixedDecimal_destroy_mv1(handle: Pointer)
    fun icu4x_FixedDecimal_new_mv1(v: Int): Pointer
    fun icu4x_FixedDecimal_multiply_pow10_mv1(handle: Pointer, power: Short): Unit
    fun icu4x_FixedDecimal_to_string_mv1(handle: Pointer, write: Pointer): ResultUnitUnit
}
internal interface FixedDecimalInterface {
    fun multiplyPow10(power: Short): Unit
    fun toString_(): Result<String>
}
/**
 * See the [Rust documentation for `FixedDecimal`](https://docs.rs/fixed_decimal/latest/fixed_decimal/struct.FixedDecimal.html) for more information.
 */
class FixedDecimal internal constructor (
    internal val handle: Pointer,
    // These ensure that anything that is borrowed is kept alive and not cleaned
    // up by the garbage collector.
    internal val selfEdges: List<Any>,
    internal var owned: Boolean,
): FixedDecimalInterface  {

    init {
        if (this.owned) {
            this.registerCleaner()
        }
    }

    private class FixedDecimalCleaner(val handle: Pointer, val lib: FixedDecimalLib) : Runnable {
        override fun run() {
            lib.icu4x_FixedDecimal_destroy_mv1(handle)
        }
    }
    private fun registerCleaner() {
        CLEANER.register(this, FixedDecimal.FixedDecimalCleaner(handle, FixedDecimal.lib));
    }

    companion object {
        internal val libClass: Class<FixedDecimalLib> = FixedDecimalLib::class.java
        internal val lib: FixedDecimalLib = Native.load("diplomat_example", libClass)
        @JvmStatic
        
        /**
         * Construct an [FixedDecimal] from an integer.
         */
        fun new_(v: Int): FixedDecimal {
            
            val returnVal = lib.icu4x_FixedDecimal_new_mv1(v);
            val selfEdges: List<Any> = listOf()
            val handle = returnVal 
            val returnOpaque = FixedDecimal(handle, selfEdges, true)
            return returnOpaque
        }
    }
    
    /**
     * Multiply the [FixedDecimal] by a given power of ten.
     *
     * See the [Rust documentation for `multiply_pow10`](https://docs.rs/fixed_decimal/latest/fixed_decimal/struct.FixedDecimal.html#method.multiply_pow10) for more information.
     */
    override fun multiplyPow10(power: Short): Unit {
        
        try {
            val returnVal = lib.icu4x_FixedDecimal_multiply_pow10_mv1(handle, power);
            
        } finally {
            java.lang.ref.Reference.reachabilityFence(this)
        }
    }
    
    /**
     * Format the [FixedDecimal] as a string.
     *
     * See the [Rust documentation for `write_to`](https://docs.rs/fixed_decimal/latest/fixed_decimal/struct.FixedDecimal.html#method.write_to) for more information.
     */
    override fun toString_(): Result<String> {
        val write = DW.lib.diplomat_buffer_write_create(0)
        try {
            val returnVal = lib.icu4x_FixedDecimal_to_string_mv1(handle, write);
            val nativeOkVal = returnVal.getNativeOk();
            if (nativeOkVal != null) {
                
                val returnString = DW.writeToString(write)
                return returnString.ok()
            } else {
                return UnitError().err()
            }
        } finally {
            java.lang.ref.Reference.reachabilityFence(this)
        }
    }

}