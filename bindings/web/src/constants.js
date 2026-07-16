export const SAMPLE_RATE = 16000;
export const FRAME_SAMPLES = 1280;
export const VAD_WINDOW = 512;
export const PARTIAL_INTERVAL_MS = 320;
export const LEVEL_INTERVAL_MS = 100;
export const PREROLL_MS = 240;
export const MIN_UTTERANCE_MS = 250;
export const TOKENS_PER_SECOND_CAP = 8;

export const TIERS = {
  tiny: { layers: 6, kvHeads: 8, kvDim: 36 },
  base: { layers: 8, kvHeads: 8, kvDim: 52 },
};
