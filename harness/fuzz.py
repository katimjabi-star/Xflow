import json
import sys
from pathlib import Path

from common import DATA, run_engine


def evaluate(stub):
    failures = []
    for wav in sorted((DATA / "fuzz").iterdir()):
        events, code, stderr = run_engine(wav, stub=stub)
        panicked = "panicked" in stderr
        if code != 0 or panicked:
            failures.append({"clip": wav.name, "exit": code, "panic": panicked})
    return {"fuzz_clips": len(list((DATA / "fuzz").iterdir())), "failures": failures}


if __name__ == "__main__":
    print(json.dumps(evaluate("--stub" in sys.argv)))
