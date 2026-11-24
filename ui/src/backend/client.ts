// The UI's one way to the backend (SPEC §9.3). Commands go out one at a time,
// in the order they were made (the order the keys were pressed), and a
// command's promise settles once the store has applied the batch of events
// it produced. State reaches the UI only through those batches.
import type { Batch, Command, CommandError, Reply, Response, StateProblem } from './contract.gen';
import type { Previews } from './previews';

/** How a backend reaches the core: the Tauri app, or the in-browser mock. */
export interface Transport {
  /** Send a command; resolves with its response. Its batch arrives through `onBatch`. */
  send(command: Command): Promise<Response>;
  /** Every batch of events, in order. */
  onBatch(listener: (batch: Batch) => void): () => void;
}

/** A command the core refused. `error` says why; the UI words the message. */
export class CommandFailure extends Error {
  constructor(readonly error: CommandError) {
    super(`command refused: ${error.type}`);
    this.name = 'CommandFailure';
  }
}

/** The engine has stopped, after a panic (NFR-REL-03): what it saved is safe, and only restarting goes on. */
export class EngineStopped extends Error {
  constructor() {
    super('the engine has stopped');
    this.name = 'EngineStopped';
  }
}

/**
 * Why the engine couldn't start (NFR-REL-03): one of the app's own files it
 * can't read, or another copy of Halid has the library open.
 */
export type NotStarted = { type: 'notStarted'; problem: StateProblem } | { type: 'alreadyOpen' };

/** The engine never started (NFR-REL-03): `why` says what stopped it. Nothing was changed. */
export class EngineNotStarted extends Error {
  constructor(readonly why: NotStarted) {
    super(`the engine couldn’t start: ${why.type}`);
    this.name = 'EngineNotStarted';
  }
}

/** The app, for Copy diagnostics (FR-HELP-05). */
export interface AppInfo {
  version: string;
  /** The OS and the processor: "macos aarch64". */
  os: string;
  /** Where the log is (FR-HELP-04), if there is one. */
  logPath: string | null;
}

/** Where the folder picker opens, and what for. */
export interface FolderPicker {
  /** A folder chosen before: the picker opens beside it, in its parent. */
  near: string;
  /** The roll whose scan's folder it looks for (FR-LIB-11), by name: "Locate…". */
  locate?: string;
}

/** What an update check found (NFR-DIST-02): the app's `updates` module. */
export type UpdateCheck =
  /** This build has no update key, as one from source: it never looks. */
  | { type: 'notSetUp' }
  /** It looked less than a day ago. */
  | { type: 'notDue' }
  | { type: 'upToDate' }
  | { type: 'available'; version: string; notes: string | null; date: string | null }
  | { type: 'failed'; reason: string };

export interface Platform {
  /** The folder picker, for an import or to locate a scan's folder (FR-LIB-11); `null` when cancelled. */
  chooseFolder(picker?: FolderPicker): Promise<string | null>;
  /** The file picker for one RAW file of these types (a flat-field); `null` when cancelled. */
  chooseRaw(extensions: readonly string[]): Promise<string | null>;
  /** Each folder dropped on the window (FR-IMP-01). Returns the way to stop listening. */
  onDropFolder(listener: (path: string) => void): () => void;
  /** Each time the window gets focus: drives may have come and gone (FR-LIB-11). Returns the way to stop listening. */
  onFocus(listener: () => void): () => void;
  /** The folder picker for where exports go (FR-EXP-10); `null` when cancelled. */
  chooseExportFolder(): Promise<string | null>;
  /** Where to export the key map to (FR-KEY-06): a save dialog; `null` when cancelled. */
  chooseKeyMapToSave(): Promise<string | null>;
  /** A key map to import: a file picker; `null` when cancelled. */
  chooseKeyMap(): Promise<string | null>;
  /**
   * The UI at this scale (1 to 2, NFR-ACC-01): the webview's zoom, and a
   * minimum window that keeps the page at least `MIN_PAGE` (domain/display.ts).
   */
  setScale(factor: number): Promise<void>;
  /**
   * Open a page in the browser. The app may open only the issue tracker's
   * new-issue page (app/capabilities): Report a problem's.
   */
  openUrl(url: string): Promise<void>;
  /** The third-party notices the app is bundled with (FR-HELP-03); null in a build without them. */
  thirdPartyNotices(): Promise<string | null>;
  /** The changelog the app is bundled with (NFR-DIST-02): What's new. Null in a build without it. */
  changelog(): Promise<string | null>;
  /** A menu item of the UI's chosen: its name in app/menu.json (macOS's Help menu). */
  onMenu(listener: (item: string) => void): () => void;
  /** Show a file or folder in the system's file manager: an export's ("Show in Finder"). */
  reveal(path: string): Promise<void>;
  quit(): Promise<void>;
  /** Each time quitting would stop an export, so the UI asks first (§10.6). Returns the way to stop listening. */
  onQuitRequested(listener: () => void): () => void;
  /** Something the UI caught going wrong, for the log (FR-HELP-04). */
  log(message: string): void;
  appInfo(): Promise<AppInfo>;
  /**
   * Look for a newer release (NFR-DIST-02): at start, at most once a day,
   * or now (`force`). Only when Preferences or Help asks: it's the one
   * request the app makes (NFR-PRIV-01).
   */
  checkUpdate(force: boolean): Promise<UpdateCheck>;
  /** Install the update the last check found, and start again. Refused while an export runs. */
  installUpdate(): Promise<void>;
}

export interface Backend {
  /** Send a command. Resolves with its reply once its batch has been applied; rejects with a `CommandFailure`. */
  call(command: Command): Promise<Reply>;
  /** Receive every batch of events, in order. */
  subscribe(listener: (batch: Batch) => void): () => void;
  /** Resolves once every command sent so far has settled. */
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
