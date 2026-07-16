# XVoice Accuracy Roadmap — Industrial-Grade Target

Goal: close the gap between on-device XVoice and cloud-class dictation
(Wispr Flow, GPT realtime, Aqua Voice) for accented conversational English.
Compiled from vendor engineering docs, benchmark papers, and July-2026
releases (sources in PROGRESS.md research notes).

## Ground truth: how the 97-98% products do it

| Product | Where it runs | Recipe |
|---|---|---|
| Wispr Flow | Cloud GPUs | Whisper-class ASR conditioned on app context + personal history → fine-tuned Llama rewrite pass (<250 ms on TensorRT); "never repeat a mistake" per-user correction memory |
| OpenAI Realtime / gpt-4o-transcribe | Cloud | Noise reduction BEFORE VAD and model; semantic (LLM) endpointing; ~22% relative better than whisper-large-v3 |
| Willow | Self-hosted GPU | Stock Whisper medium/large via ctranslate2, per-request beam/model choice |
| SuperWhisper/MacWhisper | On-device (Apple) | whisper-large-v3-turbo (809M) + optional cloud LLM pass |
| Aqua Voice | Cloud | Proprietary model + screen-context biasing; 0.9-1.0% WER on dictation |

Nobody reaches 97%+ with a 34M-parameter model. The recipe is: strong
multilingual acoustic model + clean loud audio + context biasing + LLM
correction. Each layer is adoptable on-device to a degree.

## Fixed in this codebase (2026-07-16)

1. Capture-thread starvation on Android (inference now on its own thread,
   4 s hardware buffer) — this alone caused dropped words on long sentences.
2. Streaming AGC in the Rust core (Samsung VOICE_RECOGNITION ships no AGC;
   quiet audio is the primary garble/hallucination regime for this model
   class). Target -20 dBFS RMS, clip-guarded, silence never amplified.
3. Base tier (61M) on device — ~30% relative WER improvement over tiny.

## Accent reality check (Svarah benchmark, Indian-accented English)

| Model | LibriSpeech WER | Svarah WER |
|---|---|---|
| Whisper base | 4.2 | 13.6 |
| Whisper medium | 3.1 | 8.3 |
| Whisper large | 2.7 | 7.2 |

Small English-only models degrade ~3x on accented speech. Model scale and
multilingual training are the dominant accuracy factor for our users.

## Roadmap (ranked by measured leverage)

1. **Accuracy tier: multilingual Whisper-class model** (whisper-small INT8
   ~150 MB, or July-2026 successor per latest sweep). Expected: accented WER
   from high-teens to ~8-10%. Runs real-time on S25-class CPUs.
2. **Decode-time context biasing**: personal dictionary + app context boost
   at the logit level (names, contacts, jargon) — disproportionate effect on
   perceived accuracy; Wispr/Aqua's signature move. Our custom-vocabulary
   postproc already corrects near-misses; move it into decoding.
3. **LLM second pass** behind the existing `PostProcessor` hook: on-device
   small LLM (or optional cloud) for disfluency removal, punctuation, and
   generative error correction — published 7.5-17.6% relative WERR on small
   ASR models, larger perceived gain.
4. **Hallucination guards**: VAD-gated no-speech suppression, average-logprob
   threshold with re-decode, compression-ratio check — kills worst-case
   garbage output on noisy audio.
5. **Beam 4-5 finalization** (needs non-merged decoder export) — modest WER
   gain, biggest on accented/noisy audio.
6. **Semantic endpointing**: end-of-turn from transcript content, not just
   silence (OpenAI-style) — fewer mid-sentence cuts, better finals.

## July 2026 model sweep

<!-- JULY2026 -->
