package com.xvoice.demo

import android.text.Spannable
import android.text.SpannableString
import android.text.style.ForegroundColorSpan

class TranscriptRenderer(private val textColor: Int) {

    fun render(committed: String, stable: String, volatile: String): SpannableString {
        val fullText = committed + stable + volatile
        val rendered = SpannableString(fullText)
        val stableEnd = committed.length + stable.length
        if (stableEnd > 0) {
            rendered.setSpan(
                ForegroundColorSpan(textColor),
                0,
                stableEnd,
                Spannable.SPAN_EXCLUSIVE_EXCLUSIVE
            )
        }
        if (volatile.isNotEmpty()) {
            rendered.setSpan(
                ForegroundColorSpan((textColor and 0x00FFFFFF) or (0x80 shl 24)),
                stableEnd,
                fullText.length,
                Spannable.SPAN_EXCLUSIVE_EXCLUSIVE
            )
        }
        return rendered
    }
}
