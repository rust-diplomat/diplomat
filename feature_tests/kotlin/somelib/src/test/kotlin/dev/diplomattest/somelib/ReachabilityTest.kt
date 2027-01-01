package dev.diplomattest.somelib

import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Test

class ReachabilityTest {
    @Test
    fun testChainedTemporariesUnderGcPressure() {
        val sample = "hello reachability ".repeat(200)
        for (i in 0 until 200) {
            if (i % 50 == 0) {
                System.gc()
            }
            assertEquals(sample, Foo.new_(sample).asReturning().bytes)
            assertEquals(sample, Foo.new_(sample).getBar().foo().asReturning().bytes)
            assertEquals(1u.toUByte(), RenamedMyIterable.new_(ubyteArrayOf(1u, 2u, 3u)).iterator().next())
            assertEquals(7u.toULong(), OpaqueMutexedString.fromUsize(123u).borrow().getLenAndAdd(4u))
            assertEquals("!", StructWithSlices(sample + "!", ushortArrayOf(1u, 2u)).returnLast())

            val fields = BorrowedFields.fromBarAndStrings(Foo.new_("b").getBar(), sample, sample + "u8")
            assertEquals(sample, fields.a)
            assertEquals("b", fields.b)
            assertEquals(sample + "u8", fields.c)
        }
    }
}
