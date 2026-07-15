# Blocked Items

Root cause and proposed fix for anything stubbed after 3 failed attempts, plus
environment blockers.

## ENV-1: Xcode license not accepted
- Impact: iOS binding (Phase 2) cannot be xcodebuild-verified until resolved;
  git/clang work via `DEVELOPER_DIR=/Library/Developer/CommandLineTools`.
- Proposed fix: user runs `sudo xcodebuild -license accept`.
- Status: open.

## T7-SIG: Manifest signature verification stubbed by spec
- `signature` field reserved in manifest schema; verification intentionally
  stubbed per spec.
- Proposed fix: ed25519 detached signature over canonical JSON, public keys
  distributed via models.json-style registry.
- Status: by design, future work.
