package dev.diplomattest.somelib;
import com.sun.jna.Callback
import com.sun.jna.Library
import com.sun.jna.Native
import com.sun.jna.Pointer
import com.sun.jna.Structure

internal interface BarLib: Library {
    fun Bar_destroy(handle: Pointer)
    fun Bar_foo(handle: Pointer): Pointer
}

class Bar internal constructor (
    internal val handle: Pointer,
    // These ensure that anything that is borrowed is kept alive and not cleaned
    // up by the garbage collector.
    internal val selfEdges: List<Any>,
    internal val bEdges: List<Any?>,
    internal val aEdges: List<Any?>,
    internal var owned: Boolean,
)  {

    init {
        if (this.owned) {
            this.registerCleaner()
        }
    }

    private class BarCleaner(val handle: Pointer, val lib: BarLib, val bEdges: List<Any?>, val aEdges: List<Any?>) : Runnable {
        override fun run() {
            try {
                lib.Bar_destroy(handle)
            } finally {
                java.lang.ref.Reference.reachabilityFence(this)
            }
        }
    }
    private fun registerCleaner() {
        CLEANER.register(this, Bar.BarCleaner(handle, Bar.lib, bEdges, aEdges));
    }

    companion object {
        internal val libClass: Class<BarLib> = BarLib::class.java
        internal val lib: BarLib = Native.load("diplomat_feature_tests", libClass)
    }
    
    fun foo(): Foo {
        // This lifetime edge depends on lifetimes: 'b, 'a
        val bEdges: MutableList<Any> = mutableListOf(this);
        // This lifetime edge depends on lifetimes: 'a
        val aEdges: MutableList<Any> = mutableListOf(this);
        
        try {
            val returnVal = lib.Bar_foo(handle);
            val selfEdges: List<Any> = listOf(this)
            val handle = returnVal 
            val returnOpaque = Foo(handle, selfEdges, aEdges, false)
            return returnOpaque
        } finally {
            java.lang.ref.Reference.reachabilityFence(this)
        }
    }

}