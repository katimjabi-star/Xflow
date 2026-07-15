# XVoice — Project Memory

Cross-platform, open-source, on-device voice intelligence SDK. Rust core engine +
Kotlin/Swift/wasm bindings + React web demo + Android IME. Full specification:
@docs/SPEC.md — implement it exactly. Session state: PROGRESS.md (append-only,
resumable from it alone). Blockers: BLOCKED.md. Decisions: docs/DECISIONS.md.

## Operating loop (autonomous)

PLAN → IMPLEMENT → BUILD → TEST → BENCHMARK → FIX → COMMIT → NEXT TASK.
Never ask questions; make senior-architect decisions and record them in
docs/DECISIONS.md. After 3 failed fix attempts: stub cleanly, log root cause +
proposed fix in BLOCKED.md, move on. Verify by running, never by assuming;
probe uncertain library APIs with minimal scripts in scratchpad first.
Update PROGRESS.md after every task: timestamp, task, result, test pass rate, next step.
Commit every green milestone with conventional commits (feat/fix/test/perf/docs/ux).

## Hard gates (harness-enforced; nothing merges without passing)

- WER ≤ 12% (Tiny) / ≤ 8% (Base) on LibriSpeech test-clean subset
- TTFP p50 ≤ 500 ms in-harness; first partial < 350 ms perceived; final < 700 ms after EOS
- Memory ≤ 60 MB (Tiny) / 300 MB (Base) RSS peak
- Zero panics on fuzz set (corrupted/empty/silence clips)
- Router ≥ 90% accuracy on command corpus, 0 false intents on dictation set
- Web demo: partial visible < 500 ms of speech onset (Playwright), CLS ≈ 0, every
  error code has rendered recovery UI

## Canonical constants

16 kHz mono f32 PCM, 1280-sample frames (80 ms). VAD: Silero v5, 512-sample windows,
onset p>0.5 ×3 windows, offset p<0.35 for hangover_ms (default 600, range 300–1200).
Min utterance 250 ms, max 30 s. Partials every 320 ms of new speech; stable after
unchanged ×2 partials. Pre-roll 240 ms. Ring buffer 3 s SPSC. Router threshold 0.7.

## Conventions

- NO comments in any code, any language. Self-documenting names. Docs live in markdown.
- MIT/Apache-2.0/BSD deps only; verify license BEFORE adding; record in LICENSES.md.
- Rust: stable toolchain, edition 2024, `cargo fmt` + `cargo clippy -D warnings` clean.
- Errors are typed enums surfaced through the event API; the engine never panics.
- No allocation in the capture hot path.

## Environment (this machine — verified 2026-07-15)

- Apple M5 Pro, 15 physical cores, 48 GB RAM, macOS (Darwin 25.5.0)
- Rust 1.97 via rustup (~/.cargo/bin), wasm32-unknown-unknown target installed
- Python 3.12 via uv (`uv venv` / `uv pip` — do NOT use system python3.9)
- Node 22 / npm 10; cmake 4.4 + ninja via uv tools (~/.local/bin)
- Xcode 26.6 active (xcodebuild works — iOS/Swift builds possible)
- Android SDK at ~/Library/Android/sdk, JDK 17 (compile-verify AAR/IME with ./gradlew)
- New shells pick up cargo + ~/.local/bin from ~/.zshrc / ~/.zprofile

## Phase status

Track in PROGRESS.md. Phases: 0 scaffold+harness → 1 core engine T1–T5 →
2 bindings → 3 registry/router T7 → 4 demos+IME+UX gates → 5 hardening+docs →
FINAL_REPORT.md. Harness before feature code; `harness/run_all.sh` is the scoreboard.
