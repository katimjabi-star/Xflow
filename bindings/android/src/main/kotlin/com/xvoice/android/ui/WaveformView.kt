package com.xvoice.android.ui

import android.content.Context
import android.graphics.Canvas
import android.graphics.LinearGradient
import android.graphics.Paint
import android.graphics.Shader
import android.util.AttributeSet
import android.view.View
import kotlin.math.abs
import kotlin.math.max
import kotlin.math.min

class WaveformView @JvmOverloads constructor(
    context: Context,
    attrs: AttributeSet? = null
) : View(context, attrs) {

    private val targets = FloatArray(BAR_COUNT)
    private val displayed = FloatArray(BAR_COUNT)
    private var head = 0
    private var lastFrameNanos = 0L

    private val barPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = AMBER
        strokeCap = Paint.Cap.ROUND
    }

    fun pushLevel(rmsDb: Float) {
        targets[head] = ((rmsDb + DB_RANGE) / DB_RANGE).coerceIn(MIN_LEVEL, 1f)
        head = (head + 1) % BAR_COUNT
        postInvalidateOnAnimation()
    }

    fun clear() {
        targets.fill(0f)
        postInvalidateOnAnimation()
    }

    override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) {
        super.onSizeChanged(w, h, oldw, oldh)
        if (h > 0) {
            barPaint.shader = LinearGradient(
                0f, 0f, 0f, h.toFloat(),
                AMBER, AMBER_DEEP, Shader.TileMode.CLAMP
            )
        }
    }

    override fun onDraw(canvas: Canvas) {
        super.onDraw(canvas)
        val width = width.toFloat()
        val height = height.toFloat()
        if (width <= 0f || height <= 0f) return

        val now = System.nanoTime()
        val deltaMs = if (lastFrameNanos == 0L) 16f else min(64f, (now - lastFrameNanos) / 1_000_000f)
        lastFrameNanos = now
        val smoothing = min(1f, deltaMs / 80f)

        var settled = true
        for (index in 0 until BAR_COUNT) {
            val target = targets[(head + index) % BAR_COUNT]
            val current = displayed[index]
            val next = current + (target - current) * smoothing
            displayed[index] = next
            if (abs(target - next) > 0.004f) settled = false
        }

        val slot = width / BAR_COUNT
        val barWidth = max(2f, slot * 0.5f)
        barPaint.strokeWidth = barWidth
        val centerY = height / 2f
        for (index in 0 until BAR_COUNT) {
            val halfBar = max(MIN_BAR_HALF_PX, displayed[index] * centerY * 0.92f)
            val x = slot * index + slot / 2f
            canvas.drawLine(x, centerY - halfBar, x, centerY + halfBar, barPaint)
        }
        if (!settled) postInvalidateOnAnimation()
    }

    private companion object {
        const val BAR_COUNT = 52
        const val DB_RANGE = 60f
        const val MIN_LEVEL = 0.045f
        const val MIN_BAR_HALF_PX = 2.5f
        const val AMBER = 0xFF4FD1FF.toInt()
        const val AMBER_DEEP = 0xFF7C5CFF.toInt()
    }
}
