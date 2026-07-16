import json
import sys

import jiwer

from common import DATA, REFS, run_engine

NORMALIZE = jiwer.Compose(
    [
        jiwer.ToLowerCase(),
        jiwer.RemovePunctuation(),
        jiwer.RemoveMultipleSpaces(),
        jiwer.Strip(),
        jiwer.ReduceToListOfListOfWords(),
    ]
)


def evaluate(tier, stub):
    refs, hyps = [], []
    for rel, ref in sorted(REFS.items()):
        events, code, _ = run_engine(DATA / rel, tier=tier, stub=stub, raw=not stub)
        finals = [e["text"] for e in events if e["event"] == "final"]
        hyps.append(" ".join(finals))
        refs.append(ref)
    wer = jiwer.wer(
        refs, hyps, reference_transform=NORMALIZE, hypothesis_transform=NORMALIZE
    )
    return {"tier": tier, "wer_pct": round(wer * 100.0, 2), "clips": len(refs)}


if __name__ == "__main__":
    stub = "--stub" in sys.argv
    tiers = [a for a in sys.argv[1:] if not a.startswith("--")] or ["tiny"]
    print(json.dumps([evaluate(t, stub) for t in tiers]))
