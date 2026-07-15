import json
import sys

from common import DATA, REFS, first, percentile, run_engine


def evaluate(tier, stub, max_clips=10):
    clips = [rel for rel in sorted(REFS) if rel.startswith("clean/")][:max_clips]
    ttfp, eos_to_final = [], []
    for rel in clips:
        events, code, _ = run_engine(DATA / rel, tier=tier, realtime=True, stub=stub)
        onset = first(events, "speech_start")
        partial = first(events, "partial")
        end = first(events, "speech_end")
        final = first(events, "final")
        if onset and partial:
            ttfp.append(partial["t_arrival_ms"] - onset["t_audio_ms"])
        if end and final:
            eos_to_final.append(final["t_arrival_ms"] - end["t_audio_ms"])
    return {
        "tier": tier,
        "clips": len(clips),
        "ttfp_p50_ms": round(percentile(ttfp, 50), 1),
        "ttfp_p95_ms": round(percentile(ttfp, 95), 1),
        "eos_final_p50_ms": round(percentile(eos_to_final, 50), 1),
        "eos_final_p95_ms": round(percentile(eos_to_final, 95), 1),
    }


if __name__ == "__main__":
    stub = "--stub" in sys.argv
    tiers = [a for a in sys.argv[1:] if not a.startswith("--")] or ["tiny"]
    print(json.dumps([evaluate(t, stub) for t in tiers]))
