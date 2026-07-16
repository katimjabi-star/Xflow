package com.xvoice.ime

import android.text.Spannable
import android.text.SpannableString
import android.text.style.ForegroundColorSpan

class TranscriptFormatter(private val textColor: Int) {

    fun merge(stable: String, volatile: String): SpannableString {
        val merged = SpannableString(stable + volatile)
        if (stable.isNotEmpty()) {
            merged.setSpan(
                ForegroundColorSpan(textColor),
                0,
                stable.length,
                Spannable.SPAN_EXCLUSIVE_EXCLUSIVE
            )
        }
        if (volatile.isNotEmpty()) {
            merged.setSpan(
                ForegroundColorSpan(withHalfAlpha(textColor)),
                stable.length,
                merged.length,
                Spannable.SPAN_EXCLUSIVE_EXCLUSIVE
            )
        }
        return merged
    }

    private fun withHalfAlpha(color: Int): Int =
        (color and 0x00FFFFFF) or (HALF_ALPHA shl 24)

    private companion object {
        const val HALF_ALPHA = 0x80
    }
}
