package dev.diplomattest.somelib;
import com.sun.jna.Callback
import com.sun.jna.Library
import com.sun.jna.Native
import com.sun.jna.Pointer
import com.sun.jna.Structure

internal interface LocaleLib: Library {
    fun icu4x_Locale_destroy_mv1(handle: Pointer)
    fun icu4x_Locale_new_mv1(name: Slice): Pointer
}
/**
 * An  Locale, capable of representing strings like `"en-US"`.
 *
 * See the [Rust documentation for `Locale`](https://docs.rs/icu/latest/icu/locid/struct.Locale.html) for more information.
 */
class Locale internal constructor (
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

    private class LocaleCleaner(val handle: Pointer, val lib: LocaleLib) : Runnable {
        override fun run() {
            lib.icu4x_Locale_destroy_mv1(handle)
        }
    }
    private fun registerCleaner() {
        CLEANER.register(this, Locale.LocaleCleaner(handle, Locale.lib));
    }

    companion object {
        internal val libClass: Class<LocaleLib> = LocaleLib::class.java
        internal val lib: LocaleLib = Native.load("diplomat_example", libClass)
        @JvmStatic
        
        /**
         * Construct an [Locale] from a locale identifier represented as a string.
         */
        fun new_(name: String): Locale {
            val nameSliceMemory = PrimitiveArrayTools.borrowUtf8(name)
            
            try {
                val returnVal = lib.icu4x_Locale_new_mv1(nameSliceMemory.slice);
                val selfEdges: List<Any> = listOf()
                val handle = returnVal 
                val returnOpaque = Locale(handle, selfEdges, true)
                return returnOpaque
            } finally {
                nameSliceMemory.close()
            }
        }
    }

}