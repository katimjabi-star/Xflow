import Foundation

func readWavFloats(path: String) -> [Float] {
    guard let data = FileManager.default.contents(atPath: path) else {
        fatalError("cannot read \(path)")
    }
    let bytes = [UInt8](data)
    precondition(String(bytes: bytes[0..<4], encoding: .ascii) == "RIFF", "not a RIFF file")
    precondition(String(bytes: bytes[8..<12], encoding: .ascii) == "WAVE", "not a WAVE file")
    var offset = 12
    while offset + 8 <= bytes.count {
        let id = String(bytes: bytes[offset..<offset+4], encoding: .ascii) ?? ""
        let size = Int(bytes[offset+4]) | Int(bytes[offset+5]) << 8 | Int(bytes[offset+6]) << 16 | Int(bytes[offset+7]) << 24
        if id == "data" {
            let count = size / 4
            var samples = [Float](repeating: 0, count: count)
            data.withUnsafeBytes { raw in
                let base = raw.baseAddress!.advanced(by: offset + 8)
                for i in 0..<count {
                    var bits: UInt32 = 0
                    memcpy(&bits, base.advanced(by: i * 4), 4)
                    samples[i] = Float(bitPattern: UInt32(littleEndian: bits))
                }
            }
            return samples
        }
        offset += 8 + size + (size & 1)
    }
    fatalError("no data chunk found")
}

final class CollectingListener: XvListener, @unchecked Sendable {
    private let lock = NSLock()
    private var finals: [String] = []

    func onStateChange(state: XvState) {}
    func onSpeechStart(tAudioMs: UInt64) {}
    func onAudioLevel(rmsDb: Float, tAudioMs: UInt64) {}
    func onPartial(stable: String, volatile: String, tAudioMs: UInt64) {}

    func onFinal(text: String, confidence: Float, durationMs: UInt64) {
        lock.lock()
        finals.append(text)
        lock.unlock()
    }

    func onIntent(action: String, slots: [String: String], confidence: Float) {}

    func onError(code: XvErrorCode, message: String, recoverable: Bool) {
        FileHandle.standardError.write("onError: \(code) \(message) recoverable=\(recoverable)\n".data(using: .utf8)!)
    }

    func finalText() -> String {
        lock.lock()
        defer { lock.unlock() }
        return finals.joined(separator: " ")
    }
}

@main
struct Smoke {
    static func main() throws {
        let samples = readWavFloats(path: "harness/data/clean/1221-135767-0013.wav")
        print("loaded \(samples.count) samples")

        let config = XvConfig(
            modelDir: "models",
            tier: "tiny",
            quantized: true,
            hangoverMs: 600,
            removeFillers: true,
            spokenPunctuation: true,
            inverseTextNormalization: true,
            capitalization: true,
            customVocabulary: []
        )

        let listener = CollectingListener()
        let engine = try XVoice.create(config: config, listener: listener)
        try engine.startListening()

        var i = 0
        while i < samples.count {
            let end = min(i + 1280, samples.count)
            var chunk = [Float](repeating: 0, count: 1280)
            for j in i..<end {
                chunk[j - i] = samples[j]
            }
            try engine.pushFrame(samples: chunk)
            i += 1280
        }

        let silence = [Float](repeating: 0, count: 1280)
        for _ in 0..<15 {
            try engine.pushFrame(samples: silence)
        }
        try engine.stopListening()

        var waited = 0
        while listener.finalText().isEmpty && waited < 5000 {
            Thread.sleep(forTimeInterval: 0.1)
            waited += 100
        }

        let text = listener.finalText()
        print("FINAL: \(text)")
        let lower = text.lowercased()
        if lower.contains("iron hammer") && lower.contains("governor") {
            print("PASS")
        } else {
            print("FAIL: transcription missing expected phrases")
            exit(1)
        }
    }
}
