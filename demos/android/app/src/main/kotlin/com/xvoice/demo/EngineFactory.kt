package com.xvoice.demo

import android.content.Context
import android.os.Handler
import android.os.Looper
import android.util.Log
import com.xvoice.android.BindingVoiceEngine
import com.xvoice.android.StubVoiceEngine
import com.xvoice.android.VoiceEngine
import java.io.File
import uniffi.xvoice_ffi.XvConfig

object EngineFactory {

    private const val TAG = "XVoiceEngineFactory"

    fun createAsync(context: Context, onReady: (VoiceEngine, Boolean) -> Unit) {
        val appContext = context.applicationContext
        val mainHandler = Handler(Looper.getMainLooper())
        Thread {
            val modelDir = copyModelsFromAssets(appContext)
            val result = try {
                val engine = BindingVoiceEngine(
                    XvConfig(
                        modelDir = modelDir.absolutePath,
                        tier = "base",
                        quantized = true,
                        hangoverMs = 600u,
                        removeFillers = true,
                        spokenPunctuation = true,
                        inverseTextNormalization = true,
                        capitalization = true,
                        customVocabulary = emptyList()
                    )
                )
                Log.i(TAG, "native engine ready, models at $modelDir")
                engine to true
            } catch (error: Throwable) {
                Log.w(TAG, "native engine unavailable, using stub", error)
                StubVoiceEngine() to false
            }
            mainHandler.post { onReady(result.first, result.second) }
        }.start()
    }

    private fun copyModelsFromAssets(context: Context): File {
        val root = File(context.filesDir, "models")
        val assets = context.assets
        val paths = listOf(
            "models/vad/silero_vad.onnx",
            "models/base/quantized/encoder_model.onnx",
            "models/base/quantized/decoder_model_merged.onnx",
            "models/base/tokenizer.json"
        )
        for (path in paths) {
            val target = File(context.filesDir, path)
            if (target.exists()) continue
            target.parentFile?.mkdirs()
            val staging = File(target.parentFile, "${target.name}.part")
            assets.open(path).use { input ->
                staging.outputStream().use { output -> input.copyTo(output) }
            }
            staging.renameTo(target)
            Log.i(TAG, "copied $path (${target.length()} bytes)")
        }
        return root
    }
}
