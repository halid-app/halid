// The mock backend: the real core (fc-state as WebAssembly) on the sample
// disk, with a stand-in for the shell around it (SPEC §9.3). It does what
// fc-engine does with files: loads a scan's folder when a command needs it,
// saves documents, lists folders to import and renders frames, the renders
// with the fake pixels of src/mock. Everything runs at once, so a command's
// batch, and the renders it asked for, are applied before its call returns.
import type { Batch, Command, CommandError, Effect, Input, Reply, Response, ScanId } from '../contract.gen';
import { createBackend, type Backend, type Transport } from '../client';
import { SETUPS, seed } from '../../mock/seed';
import { MockDisk } from './disk';
import { mockRenderer } from './previews';
import { loadCore, type WasmCore } from './wasm';

const LIBRARY_SCHEMA_VERSION = 1;

class MockShell implements Transport {
  private listeners = new Set<(batch: Batch) => void>();
  private seq = 0;
  private aspects = new Map<string, number>();
  private renderer;

  constructor(
    private core: WasmCore,
    private disk: MockDisk,
  ) {
    this.renderer = mockRenderer(disk, (format) => this.aspects.get(JSON.stringify(format)) ?? 1.5);
  }

  /**
   * Start the way the app does after a session in which every drive was
   * connected: the library with its cached summaries, and the scans whose
   * drives are gone marked offline.
   */
  start() {
    this.core.init({ library: { schemaVersion: LIBRARY_SCHEMA_VERSION, rolls: this.disk.library }, setups: SETUPS });
    for (const r of this.disk.library)
      for (const s of r.scans) {
        const folder = this.disk.folder(s.path)!;
        this.run({
          kind: 'fact',
          input: { type: 'scanLoaded', scan: s.id, file: folder.file, variants: [...folder.variants.values()] },
        });
      }
    this.core.init({
      library: { schemaVersion: LIBRARY_SCHEMA_VERSION, rolls: this.disk.library },
      customStocks: this.disk.customStocks,
      setups: SETUPS,
    });
    for (const r of this.disk.library)
      for (const s of r.scans)
        if (!this.disk.isOnline(s.path)) this.run({ kind: 'fact', input: { type: 'scanUnavailable', scan: s.id } });
    const catalog = this.run({ kind: 'command', input: { type: 'getCatalog' } });
    if (catalog.outcome.status === 'ok' && catalog.outcome.value.type === 'catalog')
      for (const f of catalog.outcome.value.formats) if (f.aspect) this.aspects.set(JSON.stringify(f.format), f.aspect);
  }

  onBatch(listener: (batch: Batch) => void) {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  }

  async send(command: Command): Promise<Response> {
    switch (command.type) {
      case 'scanFolder': {
        const sample = this.disk.sample(command.path);
        if (!sample) return this.refuse({ type: 'emptyFolder' });
        return this.reply({ type: 'folder', listing: sample.listing });
      }
      case 'importScan': {
        const sample = this.disk.sample(command.path);
        if (!sample) return this.refuse({ type: 'emptyFolder' });
        // As #14 will: the flat-field is the setup's, not a frame.
        const files = sample.listing.files.filter((f) => f !== sample.listing.flatField);
        const { path, target, scanSetupId, scanDate } = command;
        // The sample folder carries no state of its own yet.
        return this.run({
          kind: 'fact',
          input: { type: 'import', path, files, target, scanSetupId, scanDate, existing: null },
        });
      }
      case 'checkScan': {
        const path = this.disk.pathOf(command.scan);
        if (!path) return this.refuse({ type: 'notFound', what: 'scan', id: command.scan });
        // "Locate…": in the mock, the drive is plugged in.
        this.disk.connect(path);
        return this.load(command.scan, path);
      }
      default:
        for (const { scan, folder } of this.core.needs(command)) this.load(scan, folder);
        return this.run({ kind: 'command', input: command });
    }
  }

  private load(scan: ScanId, path: string): Response {
    const folder = this.disk.read(path);
    return this.run({
      kind: 'fact',
      input: folder
        ? { type: 'scanLoaded', scan, file: folder.file, variants: [...folder.variants.values()] }
        : { type: 'scanUnavailable', scan },
    });
  }

  private run(input: Input): Response {
    const out = this.core.handle(input);
    this.seq = out.batch.seq;
    for (const listener of this.listeners) listener(out.batch);
    this.carryOut(out.effects);
    return out.response;
  }

  /** Saves first, so renders see the settings they were asked for. */
  private carryOut(effects: Effect[]) {
    for (const e of effects) {
      if (e.type === 'write') this.disk.write(e.doc);
      else if (e.type === 'deleteVariant') this.disk.deleteVariant(e.folder, e.variant);
    }
    for (const e of effects) {
      if (e.type !== 'render') continue;
      const index = new Map(
        (this.disk.folder(this.disk.pathOf(e.scan) ?? '')?.file.scan.frames ?? []).map((f) => [f.id, f.index]),
      );
      for (const { frame, rev } of e.frames) {
        const stats = this.renderer.render({ scan: e.scan, variant: e.variant, frame, index: index.get(frame) ?? 0 });
        if (stats)
          this.run({ kind: 'fact', input: { type: 'rendered', scan: e.scan, variant: e.variant, frame, rev, stats } });
      }
    }
    // Analysis (base and roll levels) is the engine's; the mock's frames keep the seed's.
  }

  /**
   * A reply from the shell itself, with no change to the state: it is
   * caught up with the latest batch. (The UI's first command is `snapshot`,
   * so it has seen every batch number before its first shell command.)
   */
  private reply(value: Reply): Response {
    return { seq: this.seq, outcome: { status: 'ok', value } };
  }

  private refuse(value: CommandError): Response {
    return { seq: this.seq, outcome: { status: 'error', value } };
  }

  get previews() {
    return this.renderer.previews;
  }
}

/** A mock backend on a fresh copy of the sample disk. */
export async function createMockBackend(): Promise<Backend> {
  const disk = new MockDisk(seed());
  const shell = new MockShell(await loadCore(), disk);
  shell.start();
  const sample = disk.sample('/Users/eva/Scans/2026-09-22 ektar');
  return createBackend(shell, shell.previews, { chooseFolder: async () => sample?.listing.path ?? null });
}
