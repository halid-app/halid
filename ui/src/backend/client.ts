// The UI's one way to the backend (§9.3): commands in key order, each settled once its batch is applied.
import type { Batch, Command, CommandError, Reply, Response, StateProblem } from './contract.gen';
import type { Previews } from './previews';

/** The Tauri app, or the in-browser mock. */
export interface Transport {
  /** Its batch arrives through `onBatch`. */
  send(command: Command): Promise<Response>;
  onBatch(listener: (batch: Batch) => void): () => void;
}

/** The UI words the message. */
export class CommandFailure extends Error {
  constructor(readonly error: CommandError) {
    super(`command refused: ${error.type}`);
    this.name = 'CommandFailure';
  }
}

/** After a panic (NFR-REL-03): what it saved is safe, and only restarting goes on. */
export class EngineStopped extends Error {
  constructor() {
    super('the engine has stopped');
    this.name = 'EngineStopped';
  }
}

export type NotStarted = { type: 'notStarted'; problem: StateProblem } | { type: 'alreadyOpen' };

/** Nothing was changed (NFR-REL-03). */
export class EngineNotStarted extends Error {
  constructor(readonly why: NotStarted) {
    super(`the engine couldn’t start: ${why.type}`);
    this.name = 'EngineNotStarted';
  }
}

/** For Copy diagnostics (FR-HELP-05). */
export interface AppInfo {
  version: string;
  /** "macos aarch64" */
  os: string;
  logPath: string | null;
  /** It has the updater's key (NFR-DIST-02); one built from source has none, and never looks. */
  updates: boolean;
}

export interface FolderPicker {
  /** The picker opens beside it, in its parent. */
  near: string;
  /** "Locate…" (FR-LIB-11): the roll's name. */
  locate?: string;
}

/** The app's `updates` module (NFR-DIST-02). */
export type UpdateCheck =
  /** No update key, as a build from source: it never looks. */
  | { type: 'notSetUp' }
  /** It looked less than a day ago. */
  | { type: 'notDue' }
  | { type: 'upToDate' }
  | { type: 'available'; version: string; notes: string | null; date: string | null }
  | { type: 'failed'; reason: string };

export interface Platform {
  /** `null` when cancelled, as with every picker. */
  chooseFolder(picker?: FolderPicker): Promise<string | null>;
  /** A flat-field. */
  chooseRaw(extensions: readonly string[]): Promise<string | null>;
  onDropFolder(listener: (path: string) => void): () => void;
  /** Drives may have come and gone (FR-LIB-11). */
  onFocus(listener: () => void): () => void;
  chooseExportFolder(): Promise<string | null>;
  chooseKeyMapToSave(): Promise<string | null>;
  chooseKeyMap(): Promise<string | null>;
  /** 1 to 2 (NFR-ACC-01): the webview's zoom, and a minimum window that keeps the page at least `MIN_PAGE`. */
  setScale(factor: number): Promise<void>;
  /** The app may open only the issue tracker's new-issue page (app/capabilities). */
  openUrl(url: string): Promise<void>;
  /** Null in a build without them (FR-HELP-03). */
  thirdPartyNotices(): Promise<string | null>;
  /** What's new (NFR-DIST-02); null in a build without it. */
  changelog(): Promise<string | null>;
  /** Its name in app/menu.json (macOS's Help menu). */
  onMenu(listener: (item: string) => void): () => void;
  reveal(path: string): Promise<void>;
  quit(): Promise<void>;
  /** Each time quitting would stop an export, so the UI asks first (§10.6). */
  onQuitRequested(listener: () => void): () => void;
  log(message: string): void;
  appInfo(): Promise<AppInfo>;
  /** At most once a day unless `force`: it's the one request the app makes (NFR-PRIV-01). */
  checkUpdate(force: boolean): Promise<UpdateCheck>;
  /** The update the last check found, kept for its install. */
  downloadUpdate(): Promise<void>;
  /** Refused while an export runs. */
  installUpdate(): Promise<void>;
}

export interface Backend {
  /** Resolves once its batch has been applied; rejects with a `CommandFailure`. */
  call(command: Command): Promise<Reply>;
  subscribe(listener: (batch: Batch) => void): () => void;
  idle(): Promise<void>;
  readonly previews: Previews;
  readonly platform: Platform;
}

export function createBackend(transport: Transport, previews: Previews, platform: Platform): Backend {
  const listeners = new Set<(batch: Batch) => void>();
  let applied = 0;
  const waiting: { seq: number; resolve: () => void }[] = [];

  transport.onBatch((batch) => {
    for (const listener of listeners) listener(batch);
    applied = Math.max(applied, batch.seq);
    for (let i = waiting.length - 1; i >= 0; i--) {
      if (waiting[i].seq <= applied) {
        waiting[i].resolve();
        waiting.splice(i, 1);
      }
    }
  });

  const caughtUp = (seq: number) =>
    seq <= applied ? Promise.resolve() : new Promise<void>((resolve) => waiting.push({ seq, resolve }));

  let queue: Promise<unknown> = Promise.resolve();
  return {
    call(command) {
      const run = queue.then(async () => {
        const response = await transport.send(command);
        await caughtUp(response.seq);
        if (response.outcome.status === 'error') throw new CommandFailure(response.outcome.value);
        return response.outcome.value;
      });
      queue = run.catch(() => undefined);
      return run;
    },
    subscribe(listener) {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    idle: () => queue.then(() => undefined),
    previews,
    platform,
  };
}
