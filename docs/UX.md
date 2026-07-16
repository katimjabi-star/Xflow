# XVoice UX Specification — State-Feedback Map

Every surface (web demo, Android demo, IME) implements this exact mapping
from engine state to visual feedback. Perceived speed comes from partials;
text is never buffered until final.

## Engine state machine

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Initializing: create(config)
    Initializing --> Ready: models loaded
    Initializing --> Error: ModelMissing / ModelCorrupt
    Ready --> Listening: startListening()
    Listening --> Processing: endpoint (hangover elapsed / max 30 s)
    Processing --> Listening: final emitted
    Listening --> Ready: stopListening()
    Listening --> Error: unrecoverable fault
    Error --> Ready: recovery action succeeds
```

## State → feedback map

| State | Mic control | Text | Other |
|---|---|---|---|
| `Ready` | idle mic icon, neutral ring | empty-state invitation | status LED off |
| `Listening`, silence | icon pulses gently (`breathe` animation); affordance within 100 ms of tap — never waits for engine round-trip | — | amber status LED |
| `Listening`, speech | VU ring sweeps with live RMS; waveform bars stream | partial renders immediately: **stable prefix full opacity, volatile suffix 50%**, diff-rendered in place, never re-mounted | `onAudioLevel` at 10 Hz drives waveform |
| `Processing` | waveform collapses; mic core shows 3-dot shimmer | last partial stays visible | must resolve < 700 ms |
| final | — | volatile snaps to full opacity with 120 ms ease | optional tick sound (default off), light haptic on mobile |
| `Error` | — | — | never a dead end: every code renders a card with a human message + one recovery action |

## Latency masking rules

- Listening state transition renders instantly on tap (UI-local state), before
  the engine confirms.
- Partials always render; finals only replace them.
- If finalization exceeds 700 ms the last partial stays visible — never a
  spinner wipe.

## Error code → recovery action

| Code | Message | Recovery action |
|---|---|---|
| `ModelMissing` | Speech model not downloaded | Download model (inline card with size + progress + cancel) |
| `ModelCorrupt` | Model failed verification | Re-download model |
| `AudioPermissionDenied` | Microphone access is off | Open system/browser settings |
| `AudioDeviceLost` | Microphone disconnected | Retry microphone |
| `InferenceFailure` | Recognizer fault | Restart engine |
| `ManifestInvalid` | Command manifest rejected | View validation errors |
| `OutOfMemory` | Not enough memory | Switch to tiny tier |

## Command mode

Recognized intents show a confirmation chip ("Navigating to Marina Mall").
Destructive/irreversible actions hold dispatch for 2 s with an undo affordance;
non-destructive actions dispatch instantly with a toast.

## Permission and onboarding

- Pre-permission explainer (why the mic, on-device privacy claim, "audio never
  leaves your device") shows exactly once, before the OS/browser dialog.
  Denial lands on the `AudioPermissionDenied` recovery card, never a dead end.
- First-run model download: card with size, progress bar, cancel; dictation
  control disabled with a tooltip until ready.

## Accessibility

- All controls carry screen-reader labels; listening state announced via a
  live region.
- WCAG AA contrast on all text tokens.
- Full keyboard operability in the web demo (space toggles the mic).
- `prefers-reduced-motion` replaces continuous animation with static or
  low-frequency updates.
- IME preview and dictation support RTL scripts (verified with Arabic).

## Harness-enforced gates (demos/web, Playwright)

1. Permission explainer shows once, carries the zero-egress claim.
2. Listening affordance within 100 ms of tap.
3. Partial text visible within 500 ms of speech onset (fixture audio via fake
   mic device).
4. CLS < 0.02 on the transcript while partials update.
5. Final transcript lands; stats footer reports live TTFP / EOS→final.
6. Every error code renders its recovery UI.
7. Space-bar mic toggle; labeled controls.
