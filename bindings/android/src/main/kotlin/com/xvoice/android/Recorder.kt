package com.xvoice.android

import android.Manifest
import android.media.AudioFormat
import android.media.AudioRecord
import android.media.MediaRecorder
import androidx.annotation.RequiresPermission

class Recorder(private val onFrame: (FloatArray) -> Unit) {

    private var audioRecord: AudioRecord? = null
    private var captureThread: Thread? = null

    @Volatile
    private var running = false

    @RequiresPermission(Manifest.permission.RECORD_AUDIO)
    fun start() {
        if (running) return
        val minBufferBytes = AudioRecord.getMinBufferSize(
            SAMPLE_RATE_HZ,
            AudioFormat.CHANNEL_IN_MONO,
            AudioFormat.ENCODING_PCM_FLOAT
        )
        val bufferBytes = maxOf(minBufferBytes, FRAME_SAMPLES * BYTES_PER_FLOAT * BUFFERED_FRAMES)
        val record = AudioRecord(
            MediaRecorder.AudioSource.VOICE_RECOGNITION,
            SAMPLE_RATE_HZ,
            AudioFormat.CHANNEL_IN_MONO,
            AudioFormat.ENCODING_PCM_FLOAT,
            bufferBytes
        )
        if (record.state != AudioRecord.STATE_INITIALIZED) {
            record.release()
            return
        }
        audioRecord = record
        running = true
        record.startRecording()
        captureThread = Thread(::captureLoop, "xvoice-capture").also { it.start() }
    }

    fun stop() {
        if (!running) return
        running = false
        captureThread?.join(JOIN_TIMEOUT_MS)
        captureThread = null
        audioRecord?.let {
            if (it.recordingState == AudioRecord.RECORDSTATE_RECORDING) it.stop()
            it.release()
        }
        audioRecord = null
    }

    private fun captureLoop() {
        val frame = FloatArray(FRAME_SAMPLES)
        while (running) {
            val record = audioRecord ?: break
            val read = record.read(frame, 0, FRAME_SAMPLES, AudioRecord.READ_BLOCKING)
            if (read == FRAME_SAMPLES) {
                onFrame(frame.copyOf())
            } else if (read < 0) {
                break
            }
        }
    }

    private companion object {
        const val SAMPLE_RATE_HZ = 16000
        const val FRAME_SAMPLES = 1280
        const val BYTES_PER_FLOAT = 4
        const val BUFFERED_FRAMES = 50
        const val JOIN_TIMEOUT_MS = 500L
    }
}
