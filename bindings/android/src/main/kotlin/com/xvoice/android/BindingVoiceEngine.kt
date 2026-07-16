package com.xvoice.android

import android.os.Handler
import android.os.Looper
import java.util.concurrent.LinkedBlockingQueue
import uniffi.xvoice_ffi.XVoice
import uniffi.xvoice_ffi.XvConfig
import uniffi.xvoice_ffi.XvErrorCode
import uniffi.xvoice_ffi.XvException
import uniffi.xvoice_ffi.XvListener
import uniffi.xvoice_ffi.XvState

class BindingVoiceEngine(config: XvConfig) : VoiceEngine {

    private val mainHandler = Handler(Looper.getMainLooper())
    private var listener: VoiceEngineListener? = null

    override var state: EngineState = EngineState.INITIALIZING
        private set

    private val nativeListener = object : XvListener {
        override fun onStateChange(state: XvState) {
            this@BindingVoiceEngine.state = state.toEngineState()
            dispatch { it.onStateChanged(state.toEngineState()) }
        }

        override fun onSpeechStart(tAudioMs: ULong) {}

        override fun onAudioLevel(rmsDb: Float, tAudioMs: ULong) {
            dispatch { it.onAudioLevel(rmsDb) }
        }

        override fun onPartial(stable: String, volatile: String, tAudioMs: ULong) {
            dispatch { it.onPartial(stable, volatile) }
        }

        override fun onFinal(text: String, confidence: Float, durationMs: ULong) {
            dispatch { it.onFinal(text, confidence) }
        }

        override fun onIntent(action: String, slots: Map<String, String>, confidence: Float) {}

        override fun onError(code: XvErrorCode, message: String, recoverable: Boolean) {
            dispatch { it.onError(code.toEngineErrorCode(), message, recoverable) }
        }
    }

    private val native: XVoice = XVoice.create(config, nativeListener)
    private val frameQueue = LinkedBlockingQueue<FloatArray>()
    private var inferenceThread: Thread? = null

    @Volatile
    private var streaming = false

    override fun setListener(listener: VoiceEngineListener?) {
        this.listener = listener
    }

    override fun startListening() {
        if (streaming) return
        frameQueue.clear()
        streaming = true
        runNative { it.startListening() }
        inferenceThread = Thread({
            while (streaming || frameQueue.isNotEmpty()) {
                val frame = frameQueue.poll(50, java.util.concurrent.TimeUnit.MILLISECONDS)
                    ?: continue
                if (frame.isEmpty()) break
                runNative { it.pushFrame(frame.toList()) }
            }
        }, "xvoice-inference").also { it.start() }
    }

    override fun stopListening() {
        if (!streaming) return
        streaming = false
        frameQueue.offer(FloatArray(0))
        inferenceThread?.join(INFERENCE_JOIN_MS)
        inferenceThread = null
        runNative { it.stopListening() }
    }

    override fun pushFrame(frame: FloatArray) {
        if (streaming) frameQueue.offer(frame)
    }

    override fun release() {
        streaming = false
        frameQueue.offer(FloatArray(0))
        inferenceThread?.join(INFERENCE_JOIN_MS)
        inferenceThread = null
        listener = null
        native.destroy()
    }

    private companion object {
        const val INFERENCE_JOIN_MS = 8000L
    }

    private fun runNative(call: (XVoice) -> Unit) {
        try {
            call(native)
        } catch (error: XvException) {
            dispatch { it.onError(EngineErrorCode.INFERENCE_FAILURE, error.message.orEmpty(), true) }
        }
    }

    private fun dispatch(event: (VoiceEngineListener) -> Unit) {
        val target = listener ?: return
        mainHandler.post { event(target) }
    }
}

private fun XvState.toEngineState(): EngineState = when (this) {
    XvState.IDLE -> EngineState.IDLE
    XvState.INITIALIZING -> EngineState.INITIALIZING
    XvState.READY -> EngineState.READY
    XvState.LISTENING -> EngineState.LISTENING
    XvState.PROCESSING -> EngineState.PROCESSING
    XvState.ERROR -> EngineState.ERROR
}

private fun XvErrorCode.toEngineErrorCode(): EngineErrorCode = when (this) {
    XvErrorCode.MODEL_MISSING -> EngineErrorCode.MODEL_MISSING
    XvErrorCode.MODEL_CORRUPT -> EngineErrorCode.MODEL_CORRUPT
    XvErrorCode.AUDIO_PERMISSION_DENIED -> EngineErrorCode.AUDIO_PERMISSION_DENIED
    XvErrorCode.AUDIO_DEVICE_LOST -> EngineErrorCode.AUDIO_DEVICE_LOST
    XvErrorCode.INFERENCE_FAILURE -> EngineErrorCode.INFERENCE_FAILURE
    XvErrorCode.MANIFEST_INVALID -> EngineErrorCode.MANIFEST_INVALID
    XvErrorCode.OUT_OF_MEMORY -> EngineErrorCode.OUT_OF_MEMORY
}
