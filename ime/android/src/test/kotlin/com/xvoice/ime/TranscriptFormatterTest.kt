package com.xvoice.ime

import android.text.style.ForegroundColorSpan
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35])
class TranscriptFormatterTest {

    private val formatter = TranscriptFormatter(0xFFE6EBF2.toInt())

    @Test
    fun rtlArabicMergePreservesInputOrder() {
        val stable = "مرحبا "
        val volatile = "بالعالم"
        val merged = formatter.merge(stable, volatile)
        assertEquals("مرحبا بالعالم", merged.toString())
        assertArrayEquals((stable + volatile).toCharArray(), merged.toString().toCharArray())
    }

    @Test
    fun stableAndVolatileSpansCoverTheirExactRanges() {
        val stable = "مرحبا "
        val volatile = "بالعالم"
        val merged = formatter.merge(stable, volatile)
        val spans = merged.getSpans(0, merged.length, ForegroundColorSpan::class.java)
        assertEquals(2, spans.size)
        val stableSpan = spans.first { merged.getSpanStart(it) == 0 }
        val volatileSpan = spans.first { merged.getSpanStart(it) == stable.length }
        assertEquals(stable.length, merged.getSpanEnd(stableSpan))
        assertEquals(merged.length, merged.getSpanEnd(volatileSpan))
        assertEquals(0xFFE6EBF2.toInt(), stableSpan.foregroundColor)
        assertEquals(0x80E6EBF2.toInt(), volatileSpan.foregroundColor)
    }

    @Test
    fun emptyStablePrefixRendersVolatileOnly() {
        val merged = formatter.merge("", "مرحبا")
        assertEquals("مرحبا", merged.toString())
        val spans = merged.getSpans(0, merged.length, ForegroundColorSpan::class.java)
        assertEquals(1, spans.size)
        assertEquals(0x80E6EBF2.toInt(), spans[0].foregroundColor)
    }
}
