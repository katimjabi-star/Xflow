package com.xvoice.demo

import android.Manifest
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Intent
import android.content.pm.PackageManager
import android.content.res.ColorStateList
import android.net.Uri
import android.os.Bundle
import android.os.SystemClock
import android.provider.Settings
import android.util.Log
import android.view.HapticFeedbackConstants
import android.view.View
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import android.widget.Toast
import androidx.activity.result.contract.ActivityResultContracts
import androidx.appcompat.app.AppCompatActivity
import androidx.core.content.ContextCompat
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.updatePadding
import com.google.android.material.bottomsheet.BottomSheetDialog
import com.google.android.material.button.MaterialButton
import com.google.android.material.card.MaterialCardView
import com.xvoice.android.EngineErrorCode
import com.xvoice.android.EngineState
import com.xvoice.android.Recorder
import com.xvoice.android.VoiceEngine
import com.xvoice.android.VoiceEngineListener
import com.xvoice.android.ui.WaveformView
import com.xvoice.demo.ui.VuMicButton

class MainActivity : AppCompatActivity(), VoiceEngineListener {

    private var engine: VoiceEngine? = null
    private lateinit var renderer: TranscriptRenderer
    private lateinit var transcript: TextView
    private lateinit var emptyState: View
    private lateinit var transcriptScroll: ScrollView
    private lateinit var waveform: WaveformView
    private lateinit var micOrb: VuMicButton
    private lateinit var statusLed: View
    private lateinit var statState: TextView
    private lateinit var timer: TextView
    private lateinit var actionRow: LinearLayout
    private lateinit var errorCard: MaterialCardView
    private lateinit var errorMessage: TextView
    private lateinit var errorAction: MaterialButton
    private var recorder: Recorder? = null
    private val committedText = StringBuilder()
    private var uiListening = false
    private var listenStartedAt = 0L

    private val timerTick = object : Runnable {
        override fun run() {
            if (!uiListening) return
            val elapsed = (SystemClock.elapsedRealtime() - listenStartedAt) / 1000
            timer.text = String.format("%d:%02d", elapsed / 60, elapsed % 60)
            timer.postDelayed(this, 1000)
        }
    }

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
        WindowCompat.setDecorFitsSystemWindows(window, false)
        setContentView(R.layout.activity_main)
        transcript = findViewById(R.id.transcript)
        emptyState = findViewById(R.id.empty_state)
        transcriptScroll = findViewById(R.id.transcript_scroll)
        waveform = findViewById(R.id.waveform)
        micOrb = findViewById(R.id.mic_fab)
        statusLed = findViewById(R.id.status_led)
        statState = findViewById(R.id.stat_state_value)
        timer = findViewById(R.id.timer)
        actionRow = findViewById(R.id.action_row)
        errorCard = findViewById(R.id.error_card)
        errorMessage = findViewById(R.id.error_message)
        errorAction = findViewById(R.id.error_action)

        val console = findViewById<LinearLayout>(R.id.console)
        ViewCompat.setOnApplyWindowInsetsListener(console) { view, insets ->
            val bars = insets.getInsets(WindowInsetsCompat.Type.systemBars())
            view.updatePadding(top = bars.top + dp(14), bottom = bars.bottom + dp(4))
            insets
        }

        renderer = TranscriptRenderer(ContextCompat.getColor(this, R.color.ink))
        setStat(R.string.state_loading, R.color.ink_faint)
        EngineFactory.createAsync(this) { readyEngine, native ->
            engine = readyEngine
            readyEngine.setListener(this)
            micOrb.visualState = VuMicButton.VisualState.READY
            setStat(if (native) R.string.state_ready else R.string.state_stub, R.color.aurora_cyan)
        }
        micOrb.setOnClickListener {
            it.performHapticFeedback(HapticFeedbackConstants.CONFIRM)
            onMicTapped()
        }
        wireActions()
    }

    private fun wireActions() {
        findViewById<TextView>(R.id.action_copy).setOnClickListener {
            val clipboard = getSystemService(CLIPBOARD_SERVICE) as ClipboardManager
            clipboard.setPrimaryClip(ClipData.newPlainText("XVoice transcript", fullTranscript()))
            it.performHapticFeedback(HapticFeedbackConstants.CONTEXT_CLICK)
            Toast.makeText(this, R.string.copied_toast, Toast.LENGTH_SHORT).show()
        }
        findViewById<TextView>(R.id.action_share).setOnClickListener {
            val send = Intent(Intent.ACTION_SEND)
                .setType("text/plain")
                .putExtra(Intent.EXTRA_TEXT, fullTranscript())
            startActivity(Intent.createChooser(send, null))
        }
        findViewById<TextView>(R.id.action_clear).setOnClickListener {
            it.performHapticFeedback(HapticFeedbackConstants.CONTEXT_CLICK)
            committedText.setLength(0)
            transcript.text = ""
            updateChrome()
        }
    }

    private fun fullTranscript(): String = committedText.toString().trim()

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
            uiListening -> endListening()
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
        Log.i(TAG, "beginListening")
        hideError()
        uiListening = true
        listenStartedAt = SystemClock.elapsedRealtime()
        micOrb.visualState = VuMicButton.VisualState.LISTENING
        setStat(R.string.state_listening, R.color.aurora_cyan)
        setLed(R.color.aurora_cyan)
        timer.text = "0:00"
        timer.visibility = View.VISIBLE
        timer.postDelayed(timerTick, 1000)
        updateChrome()
        active.startListening()
        recorder = Recorder { frame -> active.pushFrame(frame) }.also { it.start() }
    }

    private fun endListening() {
        if (!uiListening && recorder == null) return
        Log.i(TAG, "endListening")
        recorder?.stop()
        recorder = null
        uiListening = false
        micOrb.visualState = VuMicButton.VisualState.READY
        micOrb.inSpeech = false
        timer.visibility = View.GONE
        timer.removeCallbacks(timerTick)
        setStat(R.string.state_ready, R.color.aurora_cyan)
        setLed(R.color.ink_faint)
        if (engine?.state == EngineState.LISTENING) engine?.stopListening()
        updateChrome()
    }

    private fun updateChrome() {
        val hasText = committedText.isNotEmpty() || transcript.text.isNotEmpty()
        emptyState.visibility = if (hasText || uiListening) View.GONE else View.VISIBLE
        val showActions = hasText && !uiListening
        if (showActions && actionRow.visibility != View.VISIBLE) {
            actionRow.alpha = 0f
            actionRow.translationY = dp(8).toFloat()
            actionRow.visibility = View.VISIBLE
            actionRow.animate().alpha(1f).translationY(0f).setDuration(200).start()
        } else if (!showActions) {
            actionRow.visibility = View.GONE
        }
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
        errorCard.alpha = 0f
        errorCard.translationY = dp(12).toFloat()
        errorCard.visibility = View.VISIBLE
        errorCard.animate().alpha(1f).translationY(0f).setDuration(220).start()
        errorCard.performHapticFeedback(HapticFeedbackConstants.REJECT)
        setLed(R.color.clip)
        setStat(R.string.state_error, R.color.clip)
    }

    private fun hideError() {
        errorCard.visibility = View.GONE
    }

    override fun onStateChanged(state: EngineState) {
        Log.i(TAG, "engine state -> $state (uiListening=$uiListening)")
        if (!uiListening) return
        when (state) {
            EngineState.PROCESSING -> {
                micOrb.visualState = VuMicButton.VisualState.PROCESSING
                setStat(R.string.state_processing, R.color.aurora_violet)
                setLed(R.color.aurora_violet)
            }
            EngineState.LISTENING -> {
                micOrb.visualState = VuMicButton.VisualState.LISTENING
                setStat(R.string.state_listening, R.color.aurora_cyan)
                setLed(R.color.aurora_cyan)
            }
            else -> Unit
        }
    }

    override fun onAudioLevel(rmsDb: Float) {
        waveform.pushLevel(rmsDb)
        micOrb.pushLevel(rmsDb)
    }

    override fun onPartial(stable: String, volatile: String) {
        micOrb.inSpeech = true
        transcript.text = renderer.render(committedPrefix(), stable, volatile)
        transcriptScroll.post { transcriptScroll.fullScroll(View.FOCUS_DOWN) }
    }

    override fun onFinal(text: String, confidence: Float) {
        micOrb.inSpeech = false
        committedText.append(text).append(' ')
        transcript.text = renderer.render(committedText.toString(), "", "")
        transcript.alpha = 0.82f
        transcript.animate().alpha(1f).setDuration(120).start()
        transcript.performHapticFeedback(HapticFeedbackConstants.CONTEXT_CLICK)
        transcriptScroll.post { transcriptScroll.fullScroll(View.FOCUS_DOWN) }
    }

    override fun onError(code: EngineErrorCode, message: String, recoverable: Boolean) {
        Log.w(TAG, "engine error $code: $message")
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

    private fun setStat(stringRes: Int, colorRes: Int) {
        statState.text = getString(stringRes)
        statState.setTextColor(ContextCompat.getColor(this, colorRes))
    }

    private fun setLed(colorRes: Int) {
        statusLed.backgroundTintList =
            ColorStateList.valueOf(ContextCompat.getColor(this, colorRes))
    }

    private fun dp(value: Int): Int = (value * resources.displayMetrics.density).toInt()

    private companion object {
        const val TAG = "XVoiceDemo"
        const val KEY_EXPLAINER_SHOWN = "permission_explainer_shown"
    }
}
