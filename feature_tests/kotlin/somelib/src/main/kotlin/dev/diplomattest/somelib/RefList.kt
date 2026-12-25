package dev.diplomattest.somelib;
import com.sun.jna.Callback
import com.sun.jna.Library
import com.sun.jna.Native
import com.sun.jna.Pointer
import com.sun.jna.Structure

internal interface RefListLib: Library {
    fun RefList_destroy(handle: Pointer)
    fun RefList_node(data: Pointer): Pointer
}

class RefList internal constructor (
    internal val handle: Pointer,
    // These ensure that anything that is borrowed is kept alive and not cleaned
    // up by the garbage collector.
    internal val selfEdges: List<Any>,
    internal val aEdges: List<Any?>,
    internal var owned: Boolean,
)  {

    init {
        if (this.owned) {
            this.registerCleaner()
        }
    }

    private class RefListCleaner(val handle: Pointer, val lib: RefListLib, val aEdges: List<Any?>) : Runnable {
        override fun run() {
            try {
                lib.RefList_destroy(handle)
            } finally {
                java.lang.ref.Reference.reachabilityFence(this)
            }
        }
    }
    private fun registerCleaner() {
        CLEANER.register(this, RefList.RefListCleaner(handle, RefList.lib, aEdges));
    }

    companion object {
        internal val libClass: Class<RefListLib> = RefListLib::class.java
        internal val lib: RefListLib = Native.load("diplomat_feature_tests", libClass)
        @JvmStatic
        
        fun node(data: RefListParameter): RefList {
            // This lifetime edge depends on lifetimes: 'b
            val bEdges: MutableList<Any> = mutableListOf(data);
            
            try {
                val returnVal = lib.RefList_node(data.handle);
                val selfEdges: List<Any> = listOf()
                val handle = returnVal 
                val returnOpaque = RefList(handle, selfEdges, bEdges, true)
                return returnOpaque
            } finally {
                java.lang.ref.Reference.reachabilityFence(data)
            }
        }
    }

}