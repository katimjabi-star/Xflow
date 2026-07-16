package com.xvoice.android

enum class EngineState {
    IDLE,
    INITIALIZING,
    READY,
    LISTENING,
    PROCESSING,
    ERROR
}

enum class EngineErrorCode {
    MODEL_MISSING,
    MODEL_CORRUPT,
    AUDIO_PERMISSION_DENIED,
    AUDIO_DEVICE_LOST,
    INFERENCE_FAILURE,
    MANIFEST_INVALID,
    OUT_OF_MEMORY
}

interface VoiceEngineListener {
    fun onStateChanged(state: EngineState)
    fun onAudioLevel(rmsDb: Float)
    fun onPartial(stable: String, volatile: String)
    fun onFinal(text: String, confidence: Float)
    fun onError(code: EngineErrorCode, message: String, recoverable: Boolean)
}

interface VoiceEngine {
    val state: EngineState
    fun setListener(listener: VoiceEngineListener?)
    fun startListening()
    fun stopListening()
    fun pushFrame(frame: FloatArray)
    fun release()
}
