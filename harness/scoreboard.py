import json
import sys

import fuzz
import latency
import memory
import router_eval
import wer

GATES = {
    "wer_tiny_pct": 12.0,
    "wer_base_pct": 8.0,
    "ttfp_p50_ms": 500.0,
    "mem_tiny_mb": 60.0,
    "mem_base_mb": 300.0,
    "router_accuracy_pct": 90.0,
    "router_false_intents": 0,
    "fuzz_failures": 0,
}


def gate(name, value, limit, higher_is_better=False):
    if value is None or value != value:
        return [name, "n/a", str(limit), "FAIL"]
    ok = value >= limit if higher_is_better else value <= limit
    return [name, str(value), str(limit), "PASS" if ok else "FAIL"]


def main():
    stub = "--stub" in sys.argv
    tiers = ["tiny"] if stub else ["tiny", "base"]

    wer_rows = {r["tier"]: r for r in [wer.evaluate(t, stub) for t in tiers]}
    lat_rows = {r["tier"]: r for r in [latency.evaluate(t, stub) for t in tiers]}
    mem_rows = {r["tier"]: r for r in [memory.evaluate(t, stub) for t in tiers]}
    fuzz_row = fuzz.evaluate(stub)
    router_row = router_eval.evaluate()

    rows = []
    rows.append(gate("wer_tiny_pct", wer_rows["tiny"]["wer_pct"], GATES["wer_tiny_pct"]))
    if "base" in wer_rows:
        rows.append(gate("wer_base_pct", wer_rows["base"]["wer_pct"], GATES["wer_base_pct"]))
    for tier in tiers:
        rows.append(gate(f"ttfp_p50_ms_{tier}", lat_rows[tier]["ttfp_p50_ms"], GATES["ttfp_p50_ms"]))
    rows.append(gate("mem_tiny_mb", mem_rows["tiny"]["peak_rss_mb"], GATES["mem_tiny_mb"]))
    if "base" in mem_rows:
        rows.append(gate("mem_base_mb", mem_rows["base"]["peak_rss_mb"], GATES["mem_base_mb"]))
    rows.append(gate("fuzz_failures", len(fuzz_row["failures"]), GATES["fuzz_failures"]))
    if router_row["status"] == "OK":
        rows.append(gate("router_accuracy_pct", router_row["accuracy_pct"], GATES["router_accuracy_pct"], higher_is_better=True))
        rows.append(gate("router_false_intents", router_row["false_intents"], GATES["router_false_intents"]))
    else:
        rows.append(["router", "SKIP", "phase 3", "SKIP"])

    width = [max(len(r[i]) for r in rows + [["metric", "value", "gate", "status"]]) for i in range(4)]
    header = ["metric", "value", "gate", "status"]
    print()
    print("XVOICE SCOREBOARD" + ("  (stub engine)" if stub else ""))
    print("  ".join(h.ljust(width[i]) for i, h in enumerate(header)))
    print("  ".join("-" * width[i] for i in range(4)))
    for r in rows:
        print("  ".join(r[i].ljust(width[i]) for i in range(4)))
    print()
    print("detail:", json.dumps({
        "wer": list(wer_rows.values()),
        "latency": list(lat_rows.values()),
        "memory": list(mem_rows.values()),
        "fuzz": fuzz_row,
        "router": router_row,
    }))

    scored = [r for r in rows if r[3] != "SKIP"]
    passed = sum(1 for r in scored if r[3] == "PASS")
    print(f"\nGATES: {passed}/{len(scored)} PASS")
    if "--strict" in sys.argv and passed < len(scored):
        sys.exit(1)


if __name__ == "__main__":
    main()
