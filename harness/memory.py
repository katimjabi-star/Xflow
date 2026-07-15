import json
import re
import subprocess
import sys

from common import CLI, DATA, REFS, ROOT


def peak_rss_mb(wav, tier, stub):
    cmd = ["/usr/bin/time", "-l", str(CLI), "--input", str(wav), "--tier", tier,
           "--model-dir", str(ROOT / "models")]
    if stub:
        cmd.append("--stub")
    result = subprocess.run(cmd, capture_output=True, text=True, timeout=300)
    match = re.search(r"(\d+)\s+maximum resident set size", result.stderr)
    return int(match.group(1)) / (1024 * 1024) if match else float("nan")


def evaluate(tier, stub):
    clips = [rel for rel in sorted(REFS) if rel.startswith("clean/")][:3]
    peaks = [peak_rss_mb(DATA / rel, tier, stub) for rel in clips]
    return {"tier": tier, "peak_rss_mb": round(max(peaks), 1)}


if __name__ == "__main__":
    stub = "--stub" in sys.argv
    tiers = [a for a in sys.argv[1:] if not a.startswith("--")] or ["tiny"]
    print(json.dumps([evaluate(t, stub) for t in tiers]))
