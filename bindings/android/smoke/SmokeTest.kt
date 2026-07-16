import uniffi.xvoice_ffi.XVoice
import uniffi.xvoice_ffi.XvConfig
import uniffi.xvoice_ffi.XvErrorCode
import uniffi.xvoice_ffi.XvListener
import uniffi.xvoice_ffi.XvState
import java.io.File
import java.nio.ByteBuffer
import java.nio.ByteOrder
import kotlin.system.exitProcess

fun readWavFloats(path: String): FloatArray {
    val bytes = File(path).readBytes()
    require(String(bytes, 0, 4) == "RIFF") { "not a RIFF file" }
    require(String(bytes, 8, 4) == "WAVE") { "not a WAVE file" }
    var offset = 12
    while (offset + 8 <= bytes.size) {
        val id = String(bytes, offset, 4)
        val size = ByteBuffer.wrap(bytes, offset + 4, 4).order(ByteOrder.LITTLE_ENDIAN).int
        if (id == "data") {
            val buf = ByteBuffer.wrap(bytes, offset + 8, size).order(ByteOrder.LITTLE_ENDIAN)
            val samples = FloatArray(size / 4)
            for (i in samples.indices) samples[i] = buf.float
            return samples
        }
        offset += 8 + size + (size and 1)
    }
    error("no data chunk found")
}

class CollectingListener : XvListener {
    val finals = StringBuilder()
    val partials = StringBuilder()

    @Synchronized
    override fun onStateChange(state: XvState) {}

    @Synchronized
    override fun onSpeechStart(tAudioMs: ULong) {}

    @Synchronized
    override fun onAudioLevel(rmsDb: Float, tAudioMs: ULong) {}

    @Synchronized
    override fun onPartial(stable: String, volatile: String, tAudioMs: ULong) {
        partials.setLength(0)
        partials.append(stable).append(volatile)
    }

    @Synchronized
    override fun onFinal(text: String, confidence: Float, durationMs: ULong) {
        if (finals.isNotEmpty()) finals.append(' ')
        finals.append(text)
    }

    @Synchronized
    override fun onIntent(action: String, slots: Map<String, String>, confidence: Float) {}

    @Synchronized
    override fun onError(code: XvErrorCode, message: String, recoverable: Boolean) {
        System.err.println("onError: $code $message recoverable=$recoverable")
    }

    @Synchronized
    fun finalText(): String = finals.toString()
}

fun main() {
    val samples = readWavFloats("harness/data/clean/1221-135767-0013.wav")
    println("loaded ${samples.size} samples")
    val config = XvConfig(
        modelDir = "models",
        tier = "tiny",
        quantized = true,
        hangoverMs = 600UL,
        removeFillers = true,
        spokenPunctuation = true,
        inverseTextNormalization = true,
        capitalization = true,
        customVocabulary = emptyList()
    )
    val listener = CollectingListener()
    val engine = XVoice.create(config, listener)
    engine.startListening()
    var i = 0
    while (i < samples.size) {
        val end = minOf(i + 1280, samples.size)
        val chunk = FloatArray(1280)
        samples.copyInto(chunk, 0, i, end)
        engine.pushFrame(chunk.toList())
        i += 1280
    }
    val silence = List(1280) { 0.0f }
    repeat(15) { engine.pushFrame(silence) }
    engine.stopListening()
    var waited = 0
    while (listener.finalText().isEmpty() && waited < 5000) {
        Thread.sleep(100)
        waited += 100
    }
    engine.destroy()
    val text = listener.finalText()
    println("FINAL: $text")
    val lower = text.lowercase()
    if (lower.contains("iron hammer") && lower.contains("governor")) {
        println("PASS")
    } else {
        println("FAIL: transcription missing expected phrases")
        exitProcess(1)
    }
}
