package dev.diplomattest.somelib

import com.sun.jna.Callback
import com.sun.jna.Library
import com.sun.jna.Native
import com.sun.jna.Pointer
import com.sun.jna.Structure

internal interface BorrowedFieldsWithBoundsLib: Library {
    fun BorrowedFieldsWithBounds_from_foo_and_strings(foo: Pointer, dstr16X: Slice, utf8StrZ: Slice): BorrowedFieldsWithBoundsNative
}

internal class BorrowedFieldsWithBoundsNative: Structure(), Structure.ByValue {
    @JvmField
    internal var fieldA: Slice = Slice();
    @JvmField
    internal var fieldB: Slice = Slice();
    @JvmField
    internal var fieldC: Slice = Slice();

    // Define the fields of the struct
    override fun getFieldOrder(): List<String> {
        return listOf("fieldA", "fieldB", "fieldC")
    }
}




internal class OptionBorrowedFieldsWithBoundsNative constructor(): Structure(), Structure.ByValue {
    @JvmField
    internal var value: BorrowedFieldsWithBoundsNative = BorrowedFieldsWithBoundsNative()

    @JvmField
    internal var isOk: Byte = 0

    // Define the fields of the struct
    override fun getFieldOrder(): List<String> {
        return listOf("value", "isOk")
    }

    internal fun option(): BorrowedFieldsWithBoundsNative? {
        if (isOk == 1.toByte()) {
            return value
        } else {
            return null
        }
    }


    constructor(value: BorrowedFieldsWithBoundsNative, isOk: Byte): this() {
        this.value = value
        this.isOk = isOk
    }

    companion object {
        internal fun some(value: BorrowedFieldsWithBoundsNative): OptionBorrowedFieldsWithBoundsNative {
            return OptionBorrowedFieldsWithBoundsNative(value, 1)
        }

        internal fun none(): OptionBorrowedFieldsWithBoundsNative {
            return OptionBorrowedFieldsWithBoundsNative(BorrowedFieldsWithBoundsNative(), 0)
        }
    }

}

class BorrowedFieldsWithBounds (var fieldA: String, var fieldB: String, var fieldC: String) {
    companion object {

        internal val libClass: Class<BorrowedFieldsWithBoundsLib> = BorrowedFieldsWithBoundsLib::class.java
        internal val lib: BorrowedFieldsWithBoundsLib = Native.load("diplomat_feature_tests", libClass)
        val NATIVESIZE: Long = Native.getNativeSize(BorrowedFieldsWithBoundsNative::class.java).toLong()

        internal fun fromNative(nativeStruct: BorrowedFieldsWithBoundsNative, aEdges: List<Any?>, bEdges: List<Any?>, cEdges: List<Any?>): BorrowedFieldsWithBounds {
            val fieldA: String = PrimitiveArrayTools.getUtf16(nativeStruct.fieldA)
            val fieldB: String = PrimitiveArrayTools.getUtf8(nativeStruct.fieldB)
            val fieldC: String = PrimitiveArrayTools.getUtf8(nativeStruct.fieldC)

            return BorrowedFieldsWithBounds(fieldA, fieldB, fieldC)
        }

        @JvmStatic
        
        fun fromFooAndStrings(foo: Foo, dstr16X: String, utf8StrZ: String): BorrowedFieldsWithBounds {
            // This lifetime edge depends on lifetimes: 'x, 'y, 'z
            val xEdges: MutableList<Any> = mutableListOf(foo);
            // This lifetime edge depends on lifetimes: 'y, 'z
            val yEdges: MutableList<Any> = mutableListOf(foo);
            // This lifetime edge depends on lifetimes: 'z
            val zEdges: MutableList<Any> = mutableListOf();
            val dstr16XSliceMemory = PrimitiveArrayTools.borrowUtf16(dstr16X).into(listOf(xEdges))
            val utf8StrZSliceMemory = PrimitiveArrayTools.borrowUtf8(utf8StrZ).into(listOf(zEdges))
            
            try {
                val returnVal = lib.BorrowedFieldsWithBounds_from_foo_and_strings(foo.handle, dstr16XSliceMemory.slice, utf8StrZSliceMemory.slice);
                val returnStruct = BorrowedFieldsWithBounds.fromNative(returnVal, xEdges, yEdges, zEdges)
                return returnStruct
            } finally {
                java.lang.ref.Reference.reachabilityFence(foo)
                java.lang.ref.Reference.reachabilityFence(xEdges)
                java.lang.ref.Reference.reachabilityFence(yEdges)
                java.lang.ref.Reference.reachabilityFence(zEdges)
            }
        }
    }
    internal fun toNative(aAppendArray: Array<MutableList<Any>>, bAppendArray: Array<MutableList<Any>>, cAppendArray: Array<MutableList<Any>>): BorrowedFieldsWithBoundsNative {
        var native = BorrowedFieldsWithBoundsNative()
        native.fieldA = PrimitiveArrayTools.borrowUtf16(this.fieldA).into(listOf(*aAppendArray, *bAppendArray, *cAppendArray)).slice
        native.fieldB = PrimitiveArrayTools.borrowUtf8(this.fieldB).into(listOf(*bAppendArray, *cAppendArray)).slice
        native.fieldC = PrimitiveArrayTools.borrowUtf8(this.fieldC).into(listOf(*cAppendArray)).slice
        return native
    }

    internal fun aEdges(): List<Any?> {
        return TODO("todo")
    }
    internal fun bEdges(): List<Any?> {
        return TODO("todo")
    }
    internal fun cEdges(): List<Any?> {
        return TODO("todo")
    }
}