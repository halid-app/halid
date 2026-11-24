// halid-state compiled to WebAssembly (crates/halid-wasm): the app's rules, run in
// the browser. Its interface is JSON in, JSON out. Each `loadCore()` makes a
// new instance with its own memory, so every mock backend has its own core.
import wasmUrl from './halid_wasm.wasm?url';
import type {
  Command,
  CommandError,
  Doc,
  DocRef,
  FolderImport,
  FolderSettings,
  Init,
  Input,
  Needs,
  Output,
  RawFile,
  ScanId,
} from '../contract.gen';

interface Exports {
  memory: WebAssembly.Memory;
  alloc(len: number): number;
  dealloc(ptr: number, len: number): void;
  init(ptr: number, len: number): void;
  handle(ptr: number, len: number): void;
  needs(ptr: number, len: number): void;
  document(ptr: number, len: number): void;
  relink_candidates(ptr: number, len: number): void;
  starting_over(ptr: number, len: number): void;
  importing_over(ptr: number, len: number): void;
  bringing_back(ptr: number, len: number): void;
  output_ptr(): number;
  output_len(): number;
}

/** The core, as the shell drives it. */
export interface WasmCore {
  /** Start over from these files (missing ones are empty). IDs count up from `idSeed`. */
  init(init: Partial<Init>, idSeed?: number): void;
  handle(input: Input): Output;
  /** What `command` needs first: the scans to load, and an export's destination to check. */
  needs(command: Command): Needs;
  /** A `write` effect's document as the core has it now; null once it's gone. */
  document(doc: DocRef): Doc | null;
  /** Where the other offline scans would be if they moved with `scan` to `path` ("Locate…"). */
  relinkCandidates(scan: ScanId, path: string): { scan: ScanId; path: string }[];
  /** Whether `scan` can start over from `files`, its folder's RAW files: its folder, or why not. */
  startingOver(
    scan: ScanId,
    files: RawFile[],
  ): { status: 'ok'; value: string } | { status: 'error'; value: CommandError };
  /** Whether an import may set a folder's `settings` aside and import it as `input`, the folder without them. */
  importingOver(
    settings: FolderSettings,
    input: FolderImport,
  ): { status: 'ok'; value: null } | { status: 'error'; value: CommandError };
  /** Whether a scan's earlier `settings` can come back to its folder of these RAW `files` (FR-DATA-08): its folder, or why not. */
  bringingBack(
    scan: ScanId,
    settings: FolderSettings,
    files: string[],
  ): { status: 'ok'; value: string } | { status: 'error'; value: CommandError };
}

let compiled: Promise<WebAssembly.Module> | null = null;
let bytes: (() => Promise<BufferSource>) | null = null;

/** Where the module comes from outside a browser (the tests read it from disk). */
export function setWasmSource(source: () => Promise<BufferSource>) {
  bytes = source;
  compiled = null;
}

const compile = () =>
  (compiled ??= bytes ? bytes().then((b) => WebAssembly.compile(b)) : WebAssembly.compileStreaming(fetch(wasmUrl)));

export async function loadCore(): Promise<WasmCore> {
  const instance = await WebAssembly.instantiate(await compile(), {});
  const x = instance.exports as unknown as Exports;
  const encoder = new TextEncoder();
  const decoder = new TextDecoder();

  const call = <T>(fn: (ptr: number, len: number) => void, value: unknown): T => {
    const input = encoder.encode(JSON.stringify(value));
    const ptr = x.alloc(input.length);
    new Uint8Array(x.memory.buffer, ptr, input.length).set(input);
    fn(ptr, input.length);
    x.dealloc(ptr, input.length);
    const out = JSON.parse(decoder.decode(new Uint8Array(x.memory.buffer, x.output_ptr(), x.output_len()))) as
      { ok: T } | { error: string };
    if ('error' in out) throw new Error(`halid-state: ${out.error}`);
    return out.ok;
  };

  return {
    init: (init, idSeed = 0) => call(x.init, { init, idSeed }),
    handle: (input) => call(x.handle, input),
    needs: (command) => call(x.needs, command),
    document: (doc) => call(x.document, doc),
    relinkCandidates: (scan, path) => call(x.relink_candidates, { scan, path }),
    startingOver: (scan, files) => call(x.starting_over, { scan, files }),
    importingOver: (settings, input) => call(x.importing_over, { settings, import: input }),
    bringingBack: (scan, settings, files) => call(x.bringing_back, { scan, settings, files }),
  };
}
