package com.xvoice.android.ui

import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.util.AttributeSet
import android.view.View
import kotlin.math.max

class WaveformView @JvmOverloads constructor(
    context: Context,
    attrs: AttributeSet? = null
) : View(context, attrs) {

    private val levels = FloatArray(BAR_COUNT)
    private var head = 0

    private val barPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = BAR_COLOR
        strokeCap = Paint.Cap.ROUND
    }

    fun pushLevel(rmsDb: Float) {
        levels[head] = ((rmsDb + DB_RANGE) / DB_RANGE).coerceIn(MIN_LEVEL, 1f)
        head = (head + 1) % BAR_COUNT
        invalidate()
    }

    fun clear() {
        levels.fill(0f)
        head = 0
        invalidate()
    }

    override fun onDraw(canvas: Canvas) {
        super.onDraw(canvas)
        val width = width.toFloat()
        val height = height.toFloat()
        if (width <= 0f || height <= 0f) return
        val slot = width / BAR_COUNT
        val barWidth = max(2f, slot * 0.6f)
        barPaint.strokeWidth = barWidth
        val centerY = height / 2f
        for (index in 0 until BAR_COUNT) {
            val level = levels[(head + index) % BAR_COUNT]
            val halfBar = max(MIN_BAR_HALF_PX, level * centerY * 0.9f)
            val x = slot * index + slot / 2f
            canvas.drawLine(x, centerY - halfBar, x, centerY + halfBar, barPaint)
        }
    }

    private companion object {
        const val BAR_COUNT = 48
        const val DB_RANGE = 60f
        const val MIN_LEVEL = 0.04f
        const val MIN_BAR_HALF_PX = 2f
        const val BAR_COLOR = 0xFF6FD3C7.toInt()
    }
}
