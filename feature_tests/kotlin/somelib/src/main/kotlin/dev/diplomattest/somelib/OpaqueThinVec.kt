package dev.diplomattest.somelib;
import com.sun.jna.Callback
import com.sun.jna.Library
import com.sun.jna.Native
import com.sun.jna.Pointer
import com.sun.jna.Structure

internal interface OpaqueThinVecLib: Library {
    fun OpaqueThinVec_destroy(handle: Pointer)
    fun OpaqueThinVec_create(a: Slice, b: Slice, c: Slice): Pointer
    fun OpaqueThinVec_iter(handle: Pointer): Pointer
    fun OpaqueThinVec_len(handle: Pointer): FFISizet
    fun OpaqueThinVec_get(handle: Pointer, idx: FFISizet): Pointer?
    fun OpaqueThinVec_first(handle: Pointer): Pointer?
}

class OpaqueThinVec internal constructor (
    internal val handle: Pointer,
    // These ensure that anything that is borrowed is kept alive and not cleaned
    // up by the garbage collector.
    internal val selfEdges: List<Any>,
    internal var owned: Boolean,
): Iterable<OpaqueThinIterIteratorItem> {

    init {
        if (this.owned) {
            this.registerCleaner()
        }
    }

    private class OpaqueThinVecCleaner(val handle: Pointer, val lib: OpaqueThinVecLib) : Runnable {
        override fun run() {
            lib.OpaqueThinVec_destroy(handle)
        }
    }
    private fun registerCleaner() {
        CLEANER.register(this, OpaqueThinVec.OpaqueThinVecCleaner(handle, OpaqueThinVec.lib));
    }

    companion object {
        internal val libClass: Class<OpaqueThinVecLib> = OpaqueThinVecLib::class.java
        internal val lib: OpaqueThinVecLib = Native.load("diplomat_feature_tests", libClass)
        @JvmStatic
        
        fun create(a: IntArray, b: FloatArray, c: String): OpaqueThinVec {
            val aSliceMemory = PrimitiveArrayTools.borrow(a)
            val bSliceMemory = PrimitiveArrayTools.borrow(b)
            val cSliceMemory = PrimitiveArrayTools.borrowUtf8(c)
            
            try {
                val returnVal = lib.OpaqueThinVec_create(aSliceMemory.slice, bSliceMemory.slice, cSliceMemory.slice);
                val selfEdges: List<Any> = listOf()
                val handle = returnVal 
                val returnOpaque = OpaqueThinVec(handle, selfEdges, true)
                return returnOpaque
            } finally {
                aSliceMemory.close()
                bSliceMemory.close()
                cSliceMemory.close()
            }
        }
    }
    
    override fun iterator(): OpaqueThinIter {
        // This lifetime edge depends on lifetimes: 'a
        val aEdges: MutableList<Any> = mutableListOf(this);
        
        try {
            val returnVal = lib.OpaqueThinVec_iter(handle);
            val selfEdges: List<Any> = listOf()
            val handle = returnVal 
            val returnOpaque = OpaqueThinIter(handle, selfEdges, aEdges, true)
            return returnOpaque
        } finally {
            java.lang.ref.Reference.reachabilityFence(this)
        }
    }
    
    fun len(): ULong {
        
        try {
            val returnVal = lib.OpaqueThinVec_len(handle);
            return (returnVal.toULong())
        } finally {
            java.lang.ref.Reference.reachabilityFence(this)
        }
    }
    
    internal fun getInternal(idx: ULong): OpaqueThin? {
        // This lifetime edge depends on lifetimes: 'a
        val aEdges: MutableList<Any> = mutableListOf(this);
        
        try {
            val returnVal = lib.OpaqueThinVec_get(handle, FFISizet(idx));
            val selfEdges: List<Any> = listOf(this)
            val handle = returnVal ?: return null
            val returnOpaque = OpaqueThin(handle, selfEdges, false)
            return returnOpaque
        } finally {
            java.lang.ref.Reference.reachabilityFence(this)
        }
    }
    
    fun first(): OpaqueThin? {
        // This lifetime edge depends on lifetimes: 'a
        val aEdges: MutableList<Any> = mutableListOf(this);
        
        try {
            val returnVal = lib.OpaqueThinVec_first(handle);
            val selfEdges: List<Any> = listOf(this)
            val handle = returnVal ?: return null
            val returnOpaque = OpaqueThin(handle, selfEdges, false)
            return returnOpaque
        } finally {
            java.lang.ref.Reference.reachabilityFence(this)
        }
    }

    operator fun get(index: ULong): OpaqueThin? {
        val returnVal = getInternal(index)
        if (returnVal == null) {
            throw IndexOutOfBoundsException("Index $index is out of bounds.")
        } else {
            return returnVal
        }
    }

}