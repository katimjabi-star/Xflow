import json
import subprocess
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CLI = ROOT / "target" / "release" / "xvoice-cli"
DATA = ROOT / "harness" / "data"
REFS = json.loads((DATA / "references.json").read_text())


def run_engine(wav, tier="tiny", realtime=False, stub=False, raw=False, timeout=180):
    cmd = [str(CLI), "--input", str(wav), "--tier", tier, "--model-dir", str(ROOT / "models")]
    if realtime:
        cmd.append("--realtime")
    if stub:
        cmd.append("--stub")
    if raw:
        cmd.append("--no-postproc")
    t0 = time.monotonic()
    proc = subprocess.Popen(
        cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True
    )
    events = []
    for line in proc.stdout:
        arrival = (time.monotonic() - t0) * 1000.0
        try:
            event = json.loads(line)
        except json.JSONDecodeError:
            continue
        event["t_arrival_ms"] = arrival
        events.append(event)
    proc.wait(timeout=timeout)
    stderr = proc.stderr.read()
    return events, proc.returncode, stderr


def first(events, kind):
    return next((e for e in events if e["event"] == kind), None)


def percentile(values, p):
    if not values:
        return float("nan")
    ordered = sorted(values)
    k = (len(ordered) - 1) * p / 100.0
    lo = int(k)
    hi = min(lo + 1, len(ordered) - 1)
    return ordered[lo] + (ordered[hi] - ordered[lo]) * (k - lo)
