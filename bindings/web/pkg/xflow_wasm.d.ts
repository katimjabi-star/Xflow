/* tslint:disable */
/* eslint-disable */

export class WasmEndpointer {
    free(): void;
    [Symbol.dispose](): void;
    feed(prob: number): any;
    in_speech(): boolean;
    constructor(hangover_ms: number);
    reset(): void;
}

export class WasmPostPipeline {
    free(): void;
    [Symbol.dispose](): void;
    apply(text: string): string;
    constructor(fillers: boolean, spoken_punctuation: boolean, inverse_text_normalization: boolean, capitalization: boolean, custom_vocabulary: string[]);
    set_custom_vocabulary(words: string[]): void;
}

export class WasmRouter {
    free(): void;
    [Symbol.dispose](): void;
    constructor(manifest_json: string);
    route(text: string): any;
}

export class WasmStabilizer {
    free(): void;
    [Symbol.dispose](): void;
    constructor();
    reset(): void;
    stable_prefix_len(ids: BigInt64Array): number;
}

export class WasmTokenizer {
    free(): void;
    [Symbol.dispose](): void;
    decode(ids: BigInt64Array): string;
    eos_id(): bigint;
    constructor(tokenizer_json: string);
    start_id(): bigint;
}

export type InitInput = RequestInfo | URL | Response | BufferSource | WebAssembly.Module;

export interface InitOutput {
    readonly memory: WebAssembly.Memory;
    readonly __wbg_wasmendpointer_free: (a: number, b: number) => void;
    readonly __wbg_wasmpostpipeline_free: (a: number, b: number) => void;
    readonly __wbg_wasmrouter_free: (a: number, b: number) => void;
    readonly __wbg_wasmstabilizer_free: (a: number, b: number) => void;
    readonly __wbg_wasmtokenizer_free: (a: number, b: number) => void;
    readonly wasmendpointer_feed: (a: number, b: number) => any;
    readonly wasmendpointer_in_speech: (a: number) => number;
    readonly wasmendpointer_new: (a: number) => number;
    readonly wasmendpointer_reset: (a: number) => void;
    readonly wasmpostpipeline_apply: (a: number, b: number, c: number) => [number, number];
    readonly wasmpostpipeline_new: (a: number, b: number, c: number, d: number, e: number, f: number) => number;
    readonly wasmpostpipeline_set_custom_vocabulary: (a: number, b: number, c: number) => void;
    readonly wasmrouter_new: (a: number, b: number) => [number, number, number];
    readonly wasmrouter_route: (a: number, b: number, c: number) => any;
    readonly wasmstabilizer_new: () => number;
    readonly wasmstabilizer_reset: (a: number) => void;
    readonly wasmstabilizer_stable_prefix_len: (a: number, b: number, c: number) => number;
    readonly wasmtokenizer_decode: (a: number, b: number, c: number) => [number, number];
    readonly wasmtokenizer_eos_id: (a: number) => bigint;
    readonly wasmtokenizer_new: (a: number, b: number) => [number, number, number];
    readonly wasmtokenizer_start_id: (a: number) => bigint;
    readonly __wbindgen_malloc: (a: number, b: number) => number;
    readonly __wbindgen_realloc: (a: number, b: number, c: number, d: number) => number;
    readonly __wbindgen_externrefs: WebAssembly.Table;
    readonly __wbindgen_free: (a: number, b: number, c: number) => void;
    readonly __externref_table_alloc: () => number;
    readonly __externref_table_dealloc: (a: number) => void;
    readonly __wbindgen_start: () => void;
}

export type SyncInitInput = BufferSource | WebAssembly.Module;

/**
 * Instantiates the given `module`, which can either be bytes or
 * a precompiled `WebAssembly.Module`.
 *
 * @param {{ module: SyncInitInput }} module - Passing `SyncInitInput` directly is deprecated.
 *
 * @returns {InitOutput}
 */
export function initSync(module: { module: SyncInitInput } | SyncInitInput): InitOutput;

/**
 * If `module_or_path` is {RequestInfo} or {URL}, makes a request and
 * for everything else, calls `WebAssembly.instantiate` directly.
 *
 * @param {{ module_or_path: InitInput | Promise<InitInput> }} module_or_path - Passing `InitInput` directly is deprecated.
 *
 * @returns {Promise<InitOutput>}
 */
export default function __wbg_init (module_or_path?: { module_or_path: InitInput | Promise<InitInput> } | InitInput | Promise<InitInput>): Promise<InitOutput>;
