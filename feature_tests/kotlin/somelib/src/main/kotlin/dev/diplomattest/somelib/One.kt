package dev.diplomattest.somelib;
import com.sun.jna.Callback
import com.sun.jna.Library
import com.sun.jna.Native
import com.sun.jna.Pointer
import com.sun.jna.Structure

internal interface OneLib: Library {
    fun One_destroy(handle: Pointer)
    fun One_transitivity(hold: Pointer, nohold: Pointer): Pointer
    fun One_cycle(hold: Pointer, nohold: Pointer): Pointer
    fun One_many_dependents(a: Pointer, b: Pointer, c: Pointer, d: Pointer, nohold: Pointer): Pointer
    fun One_return_outlives_param(hold: Pointer, nohold: Pointer): Pointer
    fun One_diamond_top(top: Pointer, left: Pointer, right: Pointer, bottom: Pointer): Pointer
    fun One_diamond_left(top: Pointer, left: Pointer, right: Pointer, bottom: Pointer): Pointer
    fun One_diamond_right(top: Pointer, left: Pointer, right: Pointer, bottom: Pointer): Pointer
    fun One_diamond_bottom(top: Pointer, left: Pointer, right: Pointer, bottom: Pointer): Pointer
    fun One_diamond_and_nested_types(a: Pointer, b: Pointer, c: Pointer, d: Pointer, nohold: Pointer): Pointer
    fun One_implicit_bounds(explicitHold: Pointer, implicitHold: Pointer, nohold: Pointer): Pointer
    fun One_implicit_bounds_deep(explicit: Pointer, implicit1: Pointer, implicit2: Pointer, nohold: Pointer): Pointer
}

class One internal constructor (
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

    private class OneCleaner(val handle: Pointer, val lib: OneLib, val aEdges: List<Any?>) : Runnable {
        override fun run() {
            try {
                lib.One_destroy(handle)
            } finally {
                java.lang.ref.Reference.reachabilityFence(this)
            }
        }
    }
    private fun registerCleaner() {
        CLEANER.register(this, One.OneCleaner(handle, One.lib, aEdges));
    }

    companion object {
        internal val libClass: Class<OneLib> = OneLib::class.java
        internal val lib: OneLib = Native.load("diplomat_feature_tests", libClass)
        @JvmStatic
        
        fun transitivity(hold: One, nohold: One): One {
            // This lifetime edge depends on lifetimes: 'a, 'b, 'c, 'd, 'e
            val aEdges: MutableList<Any> = mutableListOf(hold);
            
            try {
                val returnVal = lib.One_transitivity(hold.handle, nohold.handle);
                val selfEdges: List<Any> = listOf()
                val handle = returnVal 
                val returnOpaque = One(handle, selfEdges, aEdges, true)
                return returnOpaque
            } finally {
                java.lang.ref.Reference.reachabilityFence(hold)
                java.lang.ref.Reference.reachabilityFence(nohold)
            }
        }
        @JvmStatic
        
        fun cycle(hold: Two, nohold: One): One {
            // This lifetime edge depends on lifetimes: 'a, 'b, 'c
            val aEdges: MutableList<Any> = mutableListOf(hold);
            
            try {
                val returnVal = lib.One_cycle(hold.handle, nohold.handle);
                val selfEdges: List<Any> = listOf()
                val handle = returnVal 
                val returnOpaque = One(handle, selfEdges, aEdges, true)
                return returnOpaque
            } finally {
                java.lang.ref.Reference.reachabilityFence(hold)
                java.lang.ref.Reference.reachabilityFence(nohold)
            }
        }
        @JvmStatic
        
        fun manyDependents(a: One, b: One, c: Two, d: Two, nohold: Two): One {
            // This lifetime edge depends on lifetimes: 'a, 'b, 'c, 'd
            val aEdges: MutableList<Any> = mutableListOf(a, b, c, d);
            
            try {
                val returnVal = lib.One_many_dependents(a.handle, b.handle, c.handle, d.handle, nohold.handle);
                val selfEdges: List<Any> = listOf()
                val handle = returnVal 
                val returnOpaque = One(handle, selfEdges, aEdges, true)
                return returnOpaque
            } finally {
                java.lang.ref.Reference.reachabilityFence(a)
                java.lang.ref.Reference.reachabilityFence(b)
                java.lang.ref.Reference.reachabilityFence(c)
                java.lang.ref.Reference.reachabilityFence(d)
                java.lang.ref.Reference.reachabilityFence(nohold)
            }
        }
        @JvmStatic
        
        fun returnOutlivesParam(hold: Two, nohold: One): One {
            // This lifetime edge depends on lifetimes: 'long
            val longEdges: MutableList<Any> = mutableListOf(hold);
            
            try {
                val returnVal = lib.One_return_outlives_param(hold.handle, nohold.handle);
                val selfEdges: List<Any> = listOf()
                val handle = returnVal 
                val returnOpaque = One(handle, selfEdges, longEdges, true)
                return returnOpaque
            } finally {
                java.lang.ref.Reference.reachabilityFence(hold)
                java.lang.ref.Reference.reachabilityFence(nohold)
            }
        }
        @JvmStatic
        
        fun diamondTop(top: One, left: One, right: One, bottom: One): One {
            // This lifetime edge depends on lifetimes: 'top, 'left, 'right, 'bottom
            val topEdges: MutableList<Any> = mutableListOf(top, left, right, bottom);
            
            try {
                val returnVal = lib.One_diamond_top(top.handle, left.handle, right.handle, bottom.handle);
                val selfEdges: List<Any> = listOf()
                val handle = returnVal 
                val returnOpaque = One(handle, selfEdges, topEdges, true)
                return returnOpaque
            } finally {
                java.lang.ref.Reference.reachabilityFence(top)
                java.lang.ref.Reference.reachabilityFence(left)
                java.lang.ref.Reference.reachabilityFence(right)
                java.lang.ref.Reference.reachabilityFence(bottom)
            }
        }
        @JvmStatic
        
        fun diamondLeft(top: One, left: One, right: One, bottom: One): One {
            // This lifetime edge depends on lifetimes: 'left, 'bottom
            val leftEdges: MutableList<Any> = mutableListOf(left, bottom);
            
            try {
                val returnVal = lib.One_diamond_left(top.handle, left.handle, right.handle, bottom.handle);
                val selfEdges: List<Any> = listOf()
                val handle = returnVal 
                val returnOpaque = One(handle, selfEdges, leftEdges, true)
                return returnOpaque
            } finally {
                java.lang.ref.Reference.reachabilityFence(top)
                java.lang.ref.Reference.reachabilityFence(left)
                java.lang.ref.Reference.reachabilityFence(right)
                java.lang.ref.Reference.reachabilityFence(bottom)
            }
        }
        @JvmStatic
        
        fun diamondRight(top: One, left: One, right: One, bottom: One): One {
            // This lifetime edge depends on lifetimes: 'right, 'bottom
            val rightEdges: MutableList<Any> = mutableListOf(right, bottom);
            
            try {
                val returnVal = lib.One_diamond_right(top.handle, left.handle, right.handle, bottom.handle);
                val selfEdges: List<Any> = listOf()
                val handle = returnVal 
                val returnOpaque = One(handle, selfEdges, rightEdges, true)
                return returnOpaque
            } finally {
                java.lang.ref.Reference.reachabilityFence(top)
                java.lang.ref.Reference.reachabilityFence(left)
                java.lang.ref.Reference.reachabilityFence(right)
                java.lang.ref.Reference.reachabilityFence(bottom)
            }
        }
        @JvmStatic
        
        fun diamondBottom(top: One, left: One, right: One, bottom: One): One {
            // This lifetime edge depends on lifetimes: 'bottom
            val bottomEdges: MutableList<Any> = mutableListOf(bottom);
            
            try {
                val returnVal = lib.One_diamond_bottom(top.handle, left.handle, right.handle, bottom.handle);
                val selfEdges: List<Any> = listOf()
                val handle = returnVal 
                val returnOpaque = One(handle, selfEdges, bottomEdges, true)
                return returnOpaque
            } finally {
                java.lang.ref.Reference.reachabilityFence(top)
                java.lang.ref.Reference.reachabilityFence(left)
                java.lang.ref.Reference.reachabilityFence(right)
                java.lang.ref.Reference.reachabilityFence(bottom)
            }
        }
        @JvmStatic
        
        fun diamondAndNestedTypes(a: One, b: One, c: One, d: One, nohold: One): One {
            // This lifetime edge depends on lifetimes: 'a, 'b, 'c, 'd
            val aEdges: MutableList<Any> = mutableListOf(a, b, c, d);
            
            try {
                val returnVal = lib.One_diamond_and_nested_types(a.handle, b.handle, c.handle, d.handle, nohold.handle);
                val selfEdges: List<Any> = listOf()
                val handle = returnVal 
                val returnOpaque = One(handle, selfEdges, aEdges, true)
                return returnOpaque
            } finally {
                java.lang.ref.Reference.reachabilityFence(a)
                java.lang.ref.Reference.reachabilityFence(b)
                java.lang.ref.Reference.reachabilityFence(c)
                java.lang.ref.Reference.reachabilityFence(d)
                java.lang.ref.Reference.reachabilityFence(nohold)
            }
        }
        @JvmStatic
        
        fun implicitBounds(explicitHold: One, implicitHold: One, nohold: One): One {
            // This lifetime edge depends on lifetimes: 'a, 'b, 'c, 'd, 'x
            val aEdges: MutableList<Any> = mutableListOf(explicitHold, implicitHold);
            
            try {
                val returnVal = lib.One_implicit_bounds(explicitHold.handle, implicitHold.handle, nohold.handle);
                val selfEdges: List<Any> = listOf()
                val handle = returnVal 
                val returnOpaque = One(handle, selfEdges, aEdges, true)
                return returnOpaque
            } finally {
                java.lang.ref.Reference.reachabilityFence(explicitHold)
                java.lang.ref.Reference.reachabilityFence(implicitHold)
                java.lang.ref.Reference.reachabilityFence(nohold)
            }
        }
        @JvmStatic
        
        fun implicitBoundsDeep(explicit: One, implicit1: One, implicit2: One, nohold: One): One {
            // This lifetime edge depends on lifetimes: 'a, 'b, 'c, 'd
            val aEdges: MutableList<Any> = mutableListOf(explicit, implicit1, implicit2);
            
            try {
                val returnVal = lib.One_implicit_bounds_deep(explicit.handle, implicit1.handle, implicit2.handle, nohold.handle);
                val selfEdges: List<Any> = listOf()
                val handle = returnVal 
                val returnOpaque = One(handle, selfEdges, aEdges, true)
                return returnOpaque
            } finally {
                java.lang.ref.Reference.reachabilityFence(explicit)
                java.lang.ref.Reference.reachabilityFence(implicit1)
                java.lang.ref.Reference.reachabilityFence(implicit2)
                java.lang.ref.Reference.reachabilityFence(nohold)
            }
        }
    }

}