package com.xvoice.demo.ui

import android.animation.TimeAnimator
import android.content.Context
import android.graphics.Canvas
import android.graphics.Matrix
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RadialGradient
import android.graphics.RectF
import android.graphics.Shader
import android.graphics.SweepGradient
import android.provider.Settings
import android.util.AttributeSet
import android.view.MotionEvent
import android.view.View
import android.view.animation.PathInterpolator
import androidx.core.content.ContextCompat
import com.xvoice.demo.R
import kotlin.math.min
import kotlin.math.sin

class VuMicButton @JvmOverloads constructor(
    context: Context,
    attrs: AttributeSet? = null
) : View(context, attrs) {

    enum class VisualState { LOADING, READY, LISTENING, PROCESSING }

    var visualState: VisualState = VisualState.LOADING
        set(value) {
            if (field != value) {
                field = value
                invalidate()
            }
        }

    var inSpeech: Boolean = false

    private val violet = ContextCompat.getColor(context, R.color.aurora_violet)
    private val cyan = ContextCompat.getColor(context, R.color.aurora_cyan)
    private val mint = ContextCompat.getColor(context, R.color.aurora_mint)
    private val raised = ContextCompat.getColor(context, R.color.panel_raised)
    private val lineStrong = ContextCompat.getColor(context, R.color.line_strong)
    private val inkDim = ContextCompat.getColor(context, R.color.ink_dim)
    private val white = ContextCompat.getColor(context, R.color.on_orb)

    private val ringPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeWidth = dp(3f)
        strokeCap = Paint.Cap.ROUND
    }
    private val orbPaint = Paint(Paint.ANTI_ALIAS_FLAG)
    private val haloPaint = Paint(Paint.ANTI_ALIAS_FLAG)
    private val corePaint = Paint(Paint.ANTI_ALIAS_FLAG)
    private val glyphPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeWidth = dp(2.2f)
        strokeCap = Paint.Cap.ROUND
    }
    private val glyphFillPaint = Paint(Paint.ANTI_ALIAS_FLAG)
    private val dotPaint = Paint(Paint.ANTI_ALIAS_FLAG)
    private val arcBounds = RectF()
    private val glyphPath = Path()
    private val gradientMatrix = Matrix()
    private var sweepShader: SweepGradient? = null
    private var haloShader: RadialGradient? = null

    private var displayLevel = 0f
    private var targetLevel = 0f
    private var clockMs = 0L
    private val reducedMotion =
        Settings.Global.getFloat(context.contentResolver, Settings.Global.ANIMATOR_DURATION_SCALE, 1f) == 0f

    private val ticker = TimeAnimator().apply {
        setTimeListener { _, totalTime, deltaTime ->
            clockMs = totalTime
            val smoothing = min(1f, deltaTime / 90f)
            displayLevel += (targetLevel - displayLevel) * smoothing
            invalidate()
        }
    }

    private val pressOut = PathInterpolator(0.23f, 1f, 0.32f, 1f)

    init {
        isClickable = true
        isFocusable = true
        contentDescription = context.getString(R.string.mic_fab_description)
    }

    fun pushLevel(rmsDb: Float) {
        targetLevel = ((rmsDb + 70f) / 60f).coerceIn(0f, 1f)
    }

    override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) {
        super.onSizeChanged(w, h, oldw, oldh)
        val cx = w / 2f
        val cy = h / 2f
        sweepShader = SweepGradient(
            cx, cy,
            intArrayOf(violet, cyan, mint, violet),
            floatArrayOf(0f, 0.4f, 0.75f, 1f)
        )
        haloShader = RadialGradient(
            cx, cy, min(cx, cy),
            intArrayOf(cyan and 0x60FFFFFF.toInt() or (0x55 shl 24), 0x00000000),
            floatArrayOf(0.55f, 1f),
            Shader.TileMode.CLAMP
        )
        haloPaint.shader = haloShader
    }

    override fun onAttachedToWindow() {
        super.onAttachedToWindow()
        ticker.start()
    }

    override fun onDetachedFromWindow() {
        ticker.cancel()
        super.onDetachedFromWindow()
    }

    override fun onTouchEvent(event: MotionEvent): Boolean {
        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN -> animate()
                .scaleX(0.95f).scaleY(0.95f)
                .setDuration(100)
                .setInterpolator(pressOut)
                .start()
            MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> animate()
                .scaleX(1f).scaleY(1f)
                .setDuration(240)
                .setInterpolator(pressOut)
                .start()
        }
        return super.onTouchEvent(event)
    }

    override fun onDraw(canvas: Canvas) {
        super.onDraw(canvas)
        val cx = width / 2f
        val cy = height / 2f
        val outer = min(cx, cy) - dp(4f)
        val orbRadius = outer - dp(9f)

        val listening = visualState == VisualState.LISTENING
        val rotation = if (reducedMotion) 0f else (clockMs % 8000L) / 8000f * 360f

        if (listening) {
            val breath = if (reducedMotion || inSpeech) 0f
                else ((sin(clockMs / 1100.0 * Math.PI) + 1.0) / 2.0).toFloat()
            val haloRadius = orbRadius * (1.02f + displayLevel * 0.16f + breath * 0.05f)
            haloPaint.alpha = (120 + 100 * displayLevel).toInt().coerceAtMost(255)
            canvas.drawCircle(cx, cy, haloRadius.coerceAtMost(min(cx, cy) - dp(1f)), haloPaint)
        }

        sweepShader?.let { shader ->
            gradientMatrix.setRotate(rotation, cx, cy)
            shader.setLocalMatrix(gradientMatrix)
        }

        if (listening) {
            orbPaint.shader = sweepShader
            canvas.drawCircle(cx, cy, orbRadius, orbPaint)
            orbPaint.shader = null
            corePaint.color = 0x2E000000
            canvas.drawCircle(cx, cy, orbRadius, corePaint)
        } else {
            corePaint.color = raised
            canvas.drawCircle(cx, cy, orbRadius, corePaint)
            ringPaint.shader = if (visualState == VisualState.LOADING) null else sweepShader
            ringPaint.color = if (visualState == VisualState.LOADING) lineStrong else white
            canvas.drawCircle(cx, cy, orbRadius, ringPaint)
            ringPaint.shader = null
        }

        when (visualState) {
            VisualState.PROCESSING -> drawOrbitDots(canvas, cx, cy, orbRadius)
            VisualState.LOADING -> drawMicGlyph(canvas, cx, cy, inkDim, 0.5f)
            VisualState.READY -> drawMicGlyph(canvas, cx, cy, white, 1f)
            VisualState.LISTENING -> drawMicGlyph(canvas, cx, cy, white, 1f)
        }
    }

    private fun drawMicGlyph(canvas: Canvas, cx: Float, cy: Float, color: Int, alpha: Float) {
        glyphPaint.color = color
        glyphPaint.alpha = (255 * alpha).toInt()
        glyphFillPaint.color = color
        glyphFillPaint.alpha = (255 * alpha).toInt()
        val unit = dp(1.15f)
        val capsuleHalfWidth = 3f * unit
        glyphPath.reset()
        glyphPath.addRoundRect(
            cx - capsuleHalfWidth,
            cy - 9.5f * unit,
            cx + capsuleHalfWidth,
            cy + 1.5f * unit,
            capsuleHalfWidth,
            capsuleHalfWidth,
            Path.Direction.CW
        )
        canvas.drawPath(glyphPath, glyphFillPaint)
        arcBounds.set(cx - 7f * unit, cy - 6.5f * unit, cx + 7f * unit, cy + 5.5f * unit)
        canvas.drawArc(arcBounds, 20f, 140f, false, glyphPaint)
        canvas.drawLine(cx, cy + 5.5f * unit, cx, cy + 8.5f * unit, glyphPaint)
    }

    private fun drawOrbitDots(canvas: Canvas, cx: Float, cy: Float, orbRadius: Float) {
        val radius = dp(3.2f)
        val orbit = orbRadius * 0.5f
        for (index in 0..2) {
            val angle = if (reducedMotion) {
                index * 120.0
            } else {
                (clockMs / 1400.0 * 360.0 + index * 120.0) % 360.0
            }
            val rad = Math.toRadians(angle)
            dotPaint.color = when (index) {
                0 -> violet
                1 -> cyan
                else -> mint
            }
            canvas.drawCircle(
                cx + (orbit * kotlin.math.cos(rad)).toFloat(),
                cy + (orbit * sin(rad)).toFloat(),
                radius,
                dotPaint
            )
        }
    }

    private fun dp(value: Float): Float = value * resources.displayMetrics.density
}
