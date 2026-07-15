# Blocked Items

Root cause and proposed fix for anything stubbed after 3 failed attempts, plus
environment blockers.

## ENV-1: Xcode license not accepted
- Impact: iOS binding (Phase 2) cannot be xcodebuild-verified until resolved;
  git/clang work via `DEVELOPER_DIR=/Library/Developer/CommandLineTools`.
- Proposed fix: user runs `sudo xcodebuild -license accept`.
- Status: open.

## T3-BEAM: Beam search finalization not supported by model export
- Spec: "beam width 4 if the export supports it, else greedy". The merged
  KV-cache decoder export supports a single hypothesis stream per run; beam
  search would need per-beam cache duplication across If-branch state, which
  the export does not expose safely.
- Current behavior: full-context greedy finalization (permitted by spec).
- Proposed fix: re-export decoder without merged If node (separate
  uncached/cached graphs exist upstream as onnx/{tier}/*_decode.onnx) and
  implement beam with per-beam KV tensors.
- Status: by design fallback, future work.

## MEM-1: Tiny-tier 60 MB memory ceiling unreachable on desktop CPU EP
- Measured: ~250–270 MB peak RSS for tiny INT8 (encoder+decoder) on macOS
  arm64 CPU EP, vs 60 MB gate.
- Root cause: the official Moonshine merged exports are QDQ-quantized; the ORT
  CPU provider dequantizes weights to f32 at session init and the merged If
  node carries both cached/uncached branches, so resident weights ≈ 2 × f32
  size (~105 MB f32 for tiny) plus runtime structures. Verified by stage-wise
  RSS profiling.
- Attempted (all measured, none sufficient): disable cpu mem arena, disable
  mem pattern, disable prepacking, graph optimization off, CoreML EP (worse:
  647 MB + dynamic-shape rejections), quantized_4bit variant (identical RSS —
  also QDQ), original non-merged export (float32, larger).
- Proposed fixes: (1) requantize with onnxruntime MatMulNBits (QOperator
  format) so packed int4/int8 weights execute natively; (2) split merged
  decoder to avoid If-branch duplication; (3) on-device NNAPI/XNNPACK EPs
  execute QDQ int8 natively — the 60 MB ceiling is expected to hold there;
  measure on hardware in Phase 5 next steps.
- Status: gate reported honestly as FAIL on desktop scoreboard; device
  measurement pending.

## T7-SIG: Manifest signature verification stubbed by spec
- `signature` field reserved in manifest schema; verification intentionally
  stubbed per spec.
- Proposed fix: ed25519 detached signature over canonical JSON, public keys
  distributed via models.json-style registry.
- Status: by design, future work.
