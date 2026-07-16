import json
import sys
import time
from pathlib import Path

import jiwer
import onnx_asr
import soundfile as sf

ROOT = Path(__file__).resolve().parent.parent
DATA = ROOT / "harness" / "data"
REFS = json.loads((DATA / "references.json").read_text())
ACCENTED = json.loads((DATA / "accented_references.json").read_text()) if (DATA / "accented_references.json").exists() else {}
CACHE = ROOT / "harness" / "bakeoff_models"

NORMALIZE = jiwer.Compose(
    [
        jiwer.ToLowerCase(),
        jiwer.RemovePunctuation(),
        jiwer.RemoveMultipleSpaces(),
        jiwer.Strip(),
        jiwer.ReduceToListOfListOfWords(),
    ]
)

CANDIDATES = [
    ("nemo-parakeet-tdt-0.6b-v2", "int8"),
    ("nemo-parakeet-tdt-0.6b-v3", "int8"),
    ("moonshine-base", "int8"),
    ("whisper-base", "int8"),
]


def evaluate(model_name, quantization, clips):
    model = onnx_asr.load_model(model_name, quantization=quantization, path=str(CACHE / model_name))
    refs, hyps = [], []
    total_audio = 0.0
    t0 = time.time()
    for rel, ref in clips:
        audio, sr = sf.read(str(DATA / rel), dtype="float32")
        total_audio += len(audio) / sr
        hyps.append(model.recognize(audio, sample_rate=sr))
        refs.append(ref)
    wall = time.time() - t0
    wer = jiwer.wer(refs, hyps, reference_transform=NORMALIZE, hypothesis_transform=NORMALIZE)
    return {
        "model": model_name,
        "quant": quantization,
        "wer_pct": round(wer * 100.0, 2),
        "rtf": round(wall / total_audio, 3),
        "clips": len(refs),
    }


def main():
    clips = sorted(ACCENTED.items()) if "--accented" in sys.argv else sorted(REFS.items())
    only = [a for a in sys.argv[1:] if not a.startswith("--")]
    rows = []
    for name, quant in CANDIDATES:
        if only and name not in only:
            continue
        try:
            row = evaluate(name, quant, clips)
        except Exception as error:
            row = {"model": name, "quant": quant, "error": str(error)[:200]}
        rows.append(row)
        print(json.dumps(row), flush=True)
    suffix = "_accented" if "--accented" in sys.argv else ""
    (ROOT / "harness" / f"bakeoff_results{suffix}.json").write_text(json.dumps(rows, indent=2))


if __name__ == "__main__":
    main()
