/* tslint:disable */
/* eslint-disable */
export const memory: WebAssembly.Memory;
export const __wbg_wasmendpointer_free: (a: number, b: number) => void;
export const __wbg_wasmpostpipeline_free: (a: number, b: number) => void;
export const __wbg_wasmstabilizer_free: (a: number, b: number) => void;
export const __wbg_wasmtokenizer_free: (a: number, b: number) => void;
export const wasmendpointer_feed: (a: number, b: number) => any;
export const wasmendpointer_in_speech: (a: number) => number;
export const wasmendpointer_new: (a: number) => number;
export const wasmendpointer_reset: (a: number) => void;
export const wasmpostpipeline_apply: (a: number, b: number, c: number) => [number, number];
export const wasmpostpipeline_new: (a: number, b: number, c: number, d: number, e: number, f: number) => number;
export const wasmpostpipeline_set_custom_vocabulary: (a: number, b: number, c: number) => void;
export const wasmstabilizer_new: () => number;
export const wasmstabilizer_reset: (a: number) => void;
export const wasmstabilizer_stable_prefix_len: (a: number, b: number, c: number) => number;
export const wasmtokenizer_decode: (a: number, b: number, c: number) => [number, number];
export const wasmtokenizer_eos_id: (a: number) => bigint;
export const wasmtokenizer_new: (a: number, b: number) => [number, number, number];
export const wasmtokenizer_start_id: (a: number) => bigint;
export const __wbindgen_malloc: (a: number, b: number) => number;
export const __wbindgen_realloc: (a: number, b: number, c: number, d: number) => number;
export const __wbindgen_externrefs: WebAssembly.Table;
export const __wbindgen_free: (a: number, b: number, c: number) => void;
export const __externref_table_alloc: () => number;
export const __externref_table_dealloc: (a: number) => void;
export const __wbindgen_start: () => void;
