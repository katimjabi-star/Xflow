# XVoice Build Progress

Append-only log. Session is resumable from this file alone.
Format per entry: timestamp | task | result | tests | next step.

---

## 2026-07-15

### 2026-07-15T00 — Session start, environment prepared
- Toolchain installed and verified: Rust 1.97 + wasm32 target, uv + Python 3.12,
  Node 22, cmake 4.4 + ninja, Android SDK + JDK 17, Xcode 26.6 (license NOT yet
  accepted — user must run `sudo xcodebuild -license accept`; workaround for
  git/clang: `export DEVELOPER_DIR=/Library/Developer/CommandLineTools`).
- Claude Code harness config created: CLAUDE.md, .claude/settings.json
  (allowlist, deny git push/sudo), PostToolUse rustfmt/prettier hook, full spec
  saved to docs/SPEC.md.
- Result: PASS. Tests: n/a. Next: Phase 0 scaffold + harness.

### 2026-07-15T01 — Phase 0 complete: scaffold + harness vs stub engine
- Repo scaffolded (monorepo layout per spec), git initialized on main.
- Models fetched + sha256-pinned (scripts/models.sha256): Silero VAD 2.1 MB,
  Moonshine tiny 139 MB, base 306 MB (quantized + float + tokenizer each).
  Note: no "moonshine-v2" HF repo exists; using official UsefulSensors/moonshine
  (DECISIONS.md D1). Tiny ONNX dir ships no tokenizer; using
  ctranslate2/<tier>/tokenizer.json (HF tokenizers BPE format).
- Eval set built: 25 LibriSpeech test-clean clips (3–12 s, spread across
  speakers), 10 silence-padded, 5 fuzz (empty/garbage/truncated/silence/noise),
  references.json. Seed 42, reproducible via scripts/fetch_eval_data.sh.
- Rust workspace + stub engine (core/): JSONL event CLI per DECISIONS.md D3,
  WAV reader (f32/int, stereo downmix), 4 unit tests green, clippy -D warnings
  clean, fmt clean.
- Harness: wer.py (jiwer 3 API), latency.py (realtime pacing, TTFP/EOS-final
  p50/p95), memory.py (/usr/bin/time -l RSS), fuzz.py, router_eval.py
  (SKIP until phase 3), scoreboard.py, run_all.sh.
- Scoreboard (stub): WER 116.75% FAIL (expected, dummy text), TTFP p50 332 ms
  PASS, mem 2.8 MB PASS, fuzz 0 failures PASS, router SKIP. GATES 3/4.
- Phase 0 gate (run_all.sh executes end to end): PASS.
- Probes for phase 1 (DECISIONS.md D5): Moonshine ONNX contract verified in
  python (near-perfect transcription, encode 0.02 s + decode 0.15 s per 10 s
  clip); ort 2.0.0-rc.10 Rust API verified against Silero VAD ((shape, &[T])
  tensor tuples, no ndarray needed).
- Next: Phase 1 core engine T1–T5.

### 2026-07-15T02 — Phase 1 core inference + Phase 3 registry (parallel agent)
- Core modules built and tested: audio pipeline (rtrb SPSC ring, rubato
  resampler, 240 ms preroll, FileSource), Silero VAD + endpointer (spec
  thresholds, hangover, min/max utterance), Moonshine ASR port with KV-cache
  greedy decode (D5/D6), tokenizer (HF BPE decode), model manager (registry
  models.json, sha256, resumable downloads, tier selection). Real-model smoke
  tests PASS: tiny INT8 transcribes LibriSpeech clip correctly in 0.35 s,
  VAD separates speech/silence. 5 lib unit tests + 2 model tests green.
- Registry (delegated agent): xvoice-registry crate complete — validator with
  precise error paths, alignment-scoring matcher, Command/Auto modes,
  export-tools LLM schema CLI. 37 unit tests. Router eval: 100% accuracy
  (50/50), 0 false intents (20 dictation). Phase 3 gate PASS.
- Memory investigation (MEM-1 in BLOCKED.md): tiny INT8 peaks ~250–270 MB on
  desktop CPU EP vs 60 MB gate. Root cause QDQ dequant + If-node weight
  duplication. 5 mitigations tested, none sufficient; device EPs expected to
  hold ceiling; desktop scoreboard reports FAIL honestly.
- Core lib now compiles to wasm32-unknown-unknown with --no-default-features
  (ort/ureq/sysinfo feature-gated) — web binding path confirmed viable.
- Commits: 18aec99. Next: postproc module (agent in flight) → engine wiring →
  full scoreboard.
