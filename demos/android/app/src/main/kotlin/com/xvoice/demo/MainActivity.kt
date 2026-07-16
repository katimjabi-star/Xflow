package com.xvoice.demo

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Bundle
import android.provider.Settings
import android.widget.TextView
import androidx.activity.result.contract.ActivityResultContracts
import androidx.appcompat.app.AppCompatActivity
import androidx.core.content.ContextCompat
import com.google.android.material.bottomsheet.BottomSheetDialog
import com.google.android.material.button.MaterialButton
import com.google.android.material.card.MaterialCardView
import com.google.android.material.floatingactionbutton.FloatingActionButton
import com.xvoice.android.EngineErrorCode
import com.xvoice.android.EngineState
import com.xvoice.android.Recorder
import com.xvoice.android.VoiceEngine
import com.xvoice.android.VoiceEngineListener
import com.xvoice.android.ui.WaveformView

class MainActivity : AppCompatActivity(), VoiceEngineListener {

    private var engine: VoiceEngine? = null
    private lateinit var renderer: TranscriptRenderer
    private lateinit var transcript: TextView
    private lateinit var waveform: WaveformView
    private lateinit var micFab: FloatingActionButton
    private lateinit var errorCard: MaterialCardView
    private lateinit var errorMessage: TextView
    private lateinit var errorAction: MaterialButton
    private var recorder: Recorder? = null
    private val committedText = StringBuilder()

    private val permissionLauncher =
        registerForActivityResult(ActivityResultContracts.RequestPermission()) { granted ->
            if (granted) beginListening() else showError(
                getString(R.string.error_permission_denied),
                getString(R.string.action_open_settings),
                ::openAppSettings
            )
        }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContentView(R.layout.activity_main)
        transcript = findViewById(R.id.transcript)
        waveform = findViewById(R.id.waveform)
        micFab = findViewById(R.id.mic_fab)
        errorCard = findViewById(R.id.error_card)
        errorMessage = findViewById(R.id.error_message)
        errorAction = findViewById(R.id.error_action)
        renderer = TranscriptRenderer(ContextCompat.getColor(this, R.color.demo_text))
        micFab.isEnabled = false
        micFab.alpha = 0.4f
        EngineFactory.createAsync(this) { readyEngine, native ->
            engine = readyEngine
            readyEngine.setListener(this)
            micFab.isEnabled = true
            micFab.alpha = 1f
            transcript.text = if (native) {
                getString(R.string.engine_ready_native)
            } else {
                getString(R.string.engine_ready_stub)
            }
        }
        micFab.setOnClickListener { onMicTapped() }
    }

    override fun onStop() {
        endListening()
        super.onStop()
    }

    override fun onDestroy() {
        engine?.release()
        super.onDestroy()
    }

    private fun onMicTapped() {
        when {
            engine?.state == EngineState.LISTENING -> endListening()
            hasMicPermission() -> beginListening()
            else -> requestMicAccess()
        }
    }

    private fun hasMicPermission(): Boolean =
        ContextCompat.checkSelfPermission(this, Manifest.permission.RECORD_AUDIO) ==
            PackageManager.PERMISSION_GRANTED

    private fun requestMicAccess() {
        val prefs = getPreferences(MODE_PRIVATE)
        if (prefs.getBoolean(KEY_EXPLAINER_SHOWN, false)) {
            permissionLauncher.launch(Manifest.permission.RECORD_AUDIO)
            return
        }
        val sheet = BottomSheetDialog(this)
        sheet.setContentView(layoutInflater.inflate(R.layout.sheet_permission_explainer, null))
        sheet.findViewById<MaterialButton>(R.id.explainer_continue)?.setOnClickListener {
            prefs.edit().putBoolean(KEY_EXPLAINER_SHOWN, true).apply()
            sheet.dismiss()
            permissionLauncher.launch(Manifest.permission.RECORD_AUDIO)
        }
        sheet.show()
    }

    private fun beginListening() {
        val active = engine ?: return
        hideError()
        committedText.setLength(0)
        active.startListening()
        recorder = Recorder { frame -> active.pushFrame(frame) }.also { it.start() }
    }

    private fun endListening() {
        recorder?.stop()
        recorder = null
        if (engine?.state == EngineState.LISTENING) engine?.stopListening()
    }

    private fun openAppSettings() {
        hideError()
        startActivity(
            Intent(
                Settings.ACTION_APPLICATION_DETAILS_SETTINGS,
                Uri.fromParts("package", packageName, null)
            )
        )
    }

    private fun showError(message: String, actionLabel: String, action: () -> Unit) {
        errorMessage.text = message
        errorAction.text = actionLabel
        errorAction.setOnClickListener { action() }
        errorCard.visibility = android.view.View.VISIBLE
    }

    private fun hideError() {
        errorCard.visibility = android.view.View.GONE
    }

    override fun onStateChanged(state: EngineState) {
        micFab.isActivated = state == EngineState.LISTENING
        micFab.alpha = if (state == EngineState.PROCESSING) 0.6f else 1f
        if (state == EngineState.READY) waveform.clear()
    }

    override fun onAudioLevel(rmsDb: Float) {
        waveform.pushLevel(rmsDb)
    }

    override fun onPartial(stable: String, volatile: String) {
        transcript.text = renderer.render(committedPrefix(), stable, volatile)
    }

    override fun onFinal(text: String, confidence: Float) {
        committedText.append(text).append(' ')
        transcript.text = renderer.render(committedText.toString(), "", "")
    }

    override fun onError(code: EngineErrorCode, message: String, recoverable: Boolean) {
        endListening()
        when (code) {
            EngineErrorCode.AUDIO_PERMISSION_DENIED -> showError(
                getString(R.string.error_permission_denied),
                getString(R.string.action_open_settings),
                ::openAppSettings
            )
            EngineErrorCode.MODEL_MISSING -> showError(
                getString(R.string.error_model_missing),
                getString(R.string.action_download_model),
                ::hideError
            )
            EngineErrorCode.MODEL_CORRUPT -> showError(
                getString(R.string.error_model_corrupt),
                getString(R.string.action_download_model),
                ::hideError
            )
            EngineErrorCode.AUDIO_DEVICE_LOST -> showError(
                getString(R.string.error_device_lost),
                getString(R.string.action_try_again),
                ::retryListening
            )
            EngineErrorCode.INFERENCE_FAILURE -> showError(
                getString(R.string.error_inference),
                getString(R.string.action_try_again),
                ::retryListening
            )
            EngineErrorCode.MANIFEST_INVALID -> showError(
                getString(R.string.error_manifest),
                getString(R.string.action_try_again),
                ::hideError
            )
            EngineErrorCode.OUT_OF_MEMORY -> showError(
                getString(R.string.error_out_of_memory),
                getString(R.string.action_try_again),
                ::retryListening
            )
        }
    }

    private fun retryListening() {
        hideError()
        if (hasMicPermission()) beginListening() else requestMicAccess()
    }

    private fun committedPrefix(): String = committedText.toString()

    private companion object {
        const val KEY_EXPLAINER_SHOWN = "permission_explainer_shown"
    }
}
