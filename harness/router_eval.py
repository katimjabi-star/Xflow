import json
import subprocess
import sys
from pathlib import Path

from common import ROOT

ROUTER_CLI = ROOT / "target" / "release" / "xvoice-registry"
CORPUS = json.loads((ROOT / "harness" / "router_corpus.json").read_text())


def route(text, manifest):
    result = subprocess.run(
        [str(ROUTER_CLI), "route", "--manifest", str(manifest), "--text", text],
        capture_output=True,
        text=True,
        timeout=30,
    )
    if result.returncode != 0:
        return None
    return json.loads(result.stdout)


def evaluate():
    if not ROUTER_CLI.exists():
        return {"status": "SKIP", "reason": "registry CLI not built (phase 3)"}
    manifest = ROOT / CORPUS["manifest"]
    correct = 0
    for case in CORPUS["commands"]:
        matched = route(case["text"], manifest)
        if matched and matched.get("action") == case["action"]:
            correct += 1
    false_intents = 0
    for case in CORPUS["dictation"]:
        matched = route(case["text"], manifest)
        if matched and matched.get("action"):
            false_intents += 1
    total = len(CORPUS["commands"])
    return {
        "status": "OK",
        "accuracy_pct": round(100.0 * correct / total, 1),
        "commands": total,
        "false_intents": false_intents,
        "dictation": len(CORPUS["dictation"]),
    }


if __name__ == "__main__":
    print(json.dumps(evaluate()))
