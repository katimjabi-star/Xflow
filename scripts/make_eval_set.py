import json
import random
import struct
from pathlib import Path

import numpy as np
import soundfile as sf

ROOT = Path(__file__).resolve().parent.parent
SRC = ROOT / "harness" / "data" / "cache" / "LibriSpeech" / "test-clean"
OUT = ROOT / "harness" / "data"
CLEAN = OUT / "clean"
SILENCE = OUT / "silence_padded"
FUZZ = OUT / "fuzz"
SEED = 42
N_CLEAN = 25
N_SILENCE = 10
MIN_S, MAX_S = 3.0, 12.0
SR = 16000


def collect_candidates():
    rows = []
    for trans in sorted(SRC.glob("*/*/*.trans.txt")):
        for line in trans.read_text().splitlines():
            utt_id, text = line.split(" ", 1)
            flac = trans.parent / f"{utt_id}.flac"
            if flac.exists():
                info = sf.info(str(flac))
                dur = info.frames / info.samplerate
                if MIN_S <= dur <= MAX_S:
                    rows.append((utt_id, flac, text.strip(), dur))
    return rows


def pick_spread(rows, n):
    rng = random.Random(SEED)
    by_speaker = {}
    for row in rows:
        by_speaker.setdefault(row[0].split("-")[0], []).append(row)
    speakers = sorted(by_speaker)
    rng.shuffle(speakers)
    picked = []
    i = 0
    while len(picked) < n and speakers:
        spk = speakers[i % len(speakers)]
        pool = by_speaker[spk]
        if pool:
            picked.append(pool.pop(rng.randrange(len(pool))))
            i += 1
        else:
            speakers.remove(spk)
    return picked


def write_wav(path, audio):
    sf.write(str(path), audio.astype(np.float32), SR, subtype="FLOAT")


def main():
    rng = random.Random(SEED)
    for d in (CLEAN, SILENCE, FUZZ):
        d.mkdir(parents=True, exist_ok=True)
    picked = pick_spread(collect_candidates(), N_CLEAN)
    refs = {}
    for utt_id, flac, text, dur in picked:
        audio, sr = sf.read(str(flac), dtype="float32")
        assert sr == SR
        write_wav(CLEAN / f"{utt_id}.wav", audio)
        refs[f"clean/{utt_id}.wav"] = text

    for utt_id, flac, text, dur in rng.sample(picked, N_SILENCE):
        audio, _ = sf.read(str(flac), dtype="float32")
        lead = np.zeros(int(SR * rng.uniform(1.0, 3.0)), dtype=np.float32)
        tail = np.zeros(int(SR * rng.uniform(1.0, 3.0)), dtype=np.float32)
        write_wav(SILENCE / f"{utt_id}.wav", np.concatenate([lead, audio, tail]))
        refs[f"silence_padded/{utt_id}.wav"] = text

    (FUZZ / "empty.wav").write_bytes(b"")
    (FUZZ / "not_audio.wav").write_bytes(b"RIFFgarbage" + bytes(rng.randrange(256) for _ in range(512)))
    truncated_header = struct.pack("<4sI4s", b"RIFF", 36, b"WAVE")
    (FUZZ / "truncated.wav").write_bytes(truncated_header)
    write_wav(FUZZ / "pure_silence.wav", np.zeros(SR * 4, dtype=np.float32))
    noise = np.array([rng.uniform(-1, 1) for _ in range(SR * 2)], dtype=np.float32)
    write_wav(FUZZ / "white_noise.wav", noise)

    (OUT / "references.json").write_text(json.dumps(refs, indent=2, sort_keys=True))
    print(f"clean={N_CLEAN} silence={N_SILENCE} fuzz=5 refs={len(refs)}")


if __name__ == "__main__":
    main()
