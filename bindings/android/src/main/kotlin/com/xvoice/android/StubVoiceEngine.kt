package com.xvoice.android

import android.os.Handler
import android.os.Looper
import kotlin.math.log10
import kotlin.math.sqrt

class StubVoiceEngine : VoiceEngine {

    private val mainHandler = Handler(Looper.getMainLooper())
    private var listener: VoiceEngineListener? = null
    private var speechFrames = 0

    override var state: EngineState = EngineState.READY
        private set

    private val phraseWords = listOf(
        "on", "device", "voice", "intelligence", "streaming", "partials",
        "arrive", "here", "once", "the", "native", "engine", "lands"
    )

    override fun setListener(listener: VoiceEngineListener?) {
        this.listener = listener
        listener?.let { dispatch { it.onStateChanged(state) } }
    }

    override fun startListening() {
        if (state == EngineState.LISTENING) return
        speechFrames = 0
        moveTo(EngineState.LISTENING)
    }

    override fun stopListening() {
        if (state != EngineState.LISTENING) return
        moveTo(EngineState.PROCESSING)
        val finalText = phraseWords.take(wordCount().coerceAtLeast(1)).joinToString(" ")
        dispatch { it.onFinal(finalText, 0.92f) }
        moveTo(EngineState.READY)
    }

    override fun pushFrame(frame: FloatArray) {
        if (state != EngineState.LISTENING) return
        dispatch { it.onAudioLevel(rmsDb(frame)) }
        speechFrames += 1
        if (speechFrames % FRAMES_PER_PARTIAL == 0) {
            val count = wordCount()
            val stable = phraseWords.take(count - 1).joinToString(" ")
            val volatile = phraseWords[count - 1]
            dispatch { it.onPartial(stable, volatile) }
        }
    }

    override fun release() {
        listener = null
        state = EngineState.IDLE
    }

    private fun wordCount(): Int =
        ((speechFrames / FRAMES_PER_PARTIAL) + 1).coerceAtMost(phraseWords.size)

    private fun moveTo(next: EngineState) {
        state = next
        dispatch { it.onStateChanged(next) }
    }

    private fun dispatch(event: (VoiceEngineListener) -> Unit) {
        val target = listener ?: return
        mainHandler.post { event(target) }
    }

    private fun rmsDb(frame: FloatArray): Float {
        if (frame.isEmpty()) return SILENCE_DB
        var sumSquares = 0.0
        for (sample in frame) sumSquares += sample * sample
        val rms = sqrt(sumSquares / frame.size)
        if (rms < 1e-9) return SILENCE_DB
        return (20.0 * log10(rms)).toFloat().coerceIn(SILENCE_DB, 0f)
    }

    private companion object {
        const val FRAMES_PER_PARTIAL = 4
        const val SILENCE_DB = -60f
    }
}
