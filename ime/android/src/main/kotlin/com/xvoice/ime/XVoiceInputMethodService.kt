package com.xvoice.ime

import android.Manifest
import android.content.pm.PackageManager
import android.inputmethodservice.InputMethodService
import android.os.Build
import android.view.View
import android.view.inputmethod.InputMethodManager
import android.widget.ImageButton
import android.widget.TextView
import androidx.core.content.ContextCompat
import com.xvoice.android.EngineErrorCode
import com.xvoice.android.EngineState
import com.xvoice.android.Recorder
import com.xvoice.android.StubVoiceEngine
import com.xvoice.android.VoiceEngine
import com.xvoice.android.VoiceEngineListener
import com.xvoice.android.ui.WaveformView

class XVoiceInputMethodService : InputMethodService(), VoiceEngineListener {

    private lateinit var engine: VoiceEngine
    private lateinit var formatter: TranscriptFormatter
    private var recorder: Recorder? = null
    private var previewText: TextView? = null
    private var waveform: WaveformView? = null
    private var micButton: ImageButton? = null

    override fun onCreate() {
        super.onCreate()
        engine = StubVoiceEngine()
        engine.setListener(this)
        formatter = TranscriptFormatter(ContextCompat.getColor(this, R.color.keyboard_text))
    }

    override fun onCreateInputView(): View {
        val root = layoutInflater.inflate(R.layout.keyboard_view, null)
        previewText = root.findViewById(R.id.partial_preview)
        waveform = root.findViewById(R.id.waveform)
        micButton = root.findViewById<ImageButton>(R.id.mic_button).apply {
            setOnClickListener { toggleDictation() }
        }
        root.findViewById<ImageButton>(R.id.backspace_button).setOnClickListener {
            currentInputConnection?.deleteSurroundingText(1, 0)
        }
        root.findViewById<ImageButton>(R.id.switch_keyboard_button).setOnClickListener {
            switchAwayFromThisKeyboard()
        }
        return root
    }

    override fun onFinishInputView(finishingInput: Boolean) {
        stopDictation()
        super.onFinishInputView(finishingInput)
    }

    override fun onDestroy() {
        stopDictation()
        engine.release()
        super.onDestroy()
    }

    private fun toggleDictation() {
        if (engine.state == EngineState.LISTENING) stopDictation() else startDictation()
    }

    private fun startDictation() {
        val granted = ContextCompat.checkSelfPermission(this, Manifest.permission.RECORD_AUDIO) ==
            PackageManager.PERMISSION_GRANTED
        if (!granted) {
            previewText?.setText(R.string.mic_permission_hint)
            return
        }
        engine.startListening()
        recorder = Recorder { frame -> engine.pushFrame(frame) }.also { it.start() }
    }

    private fun stopDictation() {
        recorder?.stop()
        recorder = null
        if (engine.state == EngineState.LISTENING) engine.stopListening()
    }

    private fun switchAwayFromThisKeyboard() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            switchToNextInputMethod(false)
        } else {
            val token = window?.window?.attributes?.token ?: return
            val imm = getSystemService(INPUT_METHOD_SERVICE) as InputMethodManager
            @Suppress("DEPRECATION")
            imm.switchToNextInputMethod(token, false)
        }
    }

    override fun onStateChanged(state: EngineState) {
        micButton?.isActivated = state == EngineState.LISTENING
        micButton?.alpha = if (state == EngineState.PROCESSING) 0.5f else 1f
        if (state == EngineState.READY) waveform?.clear()
    }

    override fun onAudioLevel(rmsDb: Float) {
        waveform?.pushLevel(rmsDb)
    }

    override fun onPartial(stable: String, volatile: String) {
        previewText?.text = formatter.merge(stable, volatile)
        currentInputConnection?.setComposingText(stable, 1)
    }

    override fun onFinal(text: String, confidence: Float) {
        currentInputConnection?.commitText(text, 1)
        previewText?.setText(R.string.preview_hint)
    }

    override fun onError(code: EngineErrorCode, message: String, recoverable: Boolean) {
        previewText?.text = message
        stopDictation()
    }
}
