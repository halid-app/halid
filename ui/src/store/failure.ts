// When something goes wrong (NFR-REL-03), a slice of the app store: what
// the UI caught goes in the log (FR-HELP-04) and the user hears of it; a
// failure the app can't go on from takes the whole window, and says what
// to do. Copy diagnostics (FR-HELP-05) is here too, for the report.
import { backend, EngineStopped } from '../backend';
import { diagnosticsText } from '../domain/diagnostics';
import { useData } from './data';
import type { SliceHost } from './slice';

/** What took the window: the engine stopped, or the UI hit an error it can't draw past. */
export type Failure = { kind: 'stopped' } | { kind: 'crashed'; message: string };

export interface FailureState {
  failure: Failure | null;
}

export const initialFailure = (): FailureState => ({ failure: null });

export interface FailureActions {
  fail(failure: Failure): void;
  /** The version, OS, GPU, camera and log's path, to the clipboard. */
  copyDiagnostics(): Promise<void>;
}

/** What the failures need from the app store they live in. */
export type FailureHost = Pick<SliceHost<FailureState>, 'set' | 'toast'>;

/** The diagnostics, read from the app and the engine now: the open scan's camera is the engine's to say. */
export async function gatherDiagnostics(): Promise<string> {
  const b = backend();
  const [info, reply] = await Promise.all([b.platform.appInfo(), b.call({ type: 'scanCamera' }).catch(() => null)]);
  const camera = reply?.type === 'scanCamera' ? reply.camera : null;
  return diagnosticsText(info, useData.getState().preview, camera);
}

export function failureActions(host: FailureHost): FailureActions {
  return {
    fail(failure) {
      host.set({ failure });
    },
    async copyDiagnostics() {
      const text = await gatherDiagnostics();
      try {
        await navigator.clipboard.writeText(text);
        host.toast('Diagnostics copied — paste them into your report');
      } catch {
        host.toast('Couldn’t copy the diagnostics');
      }
    },
  };
}

/** An error's words for the log, with its stack when it has one. */
export const errorLine = (e: unknown) => (e instanceof Error ? (e.stack ?? `${e.name}: ${e.message}`) : String(e));

/**
 * Catch what nothing else did: an error thrown outside React, or a promise
 * rejected with nothing to handle it. It goes in the log, and the user
 * hears of it; the engine stopping takes the window. `fail` and `toast`
 * are the store's.
 */
export function catchFailures(fail: (f: Failure) => void, toast: (msg: string) => void) {
  const caught = (e: unknown) => {
    if (e instanceof EngineStopped) return fail({ kind: 'stopped' });
    backend().platform.log(errorLine(e));
    toast('Something went wrong — it’s in the log. Copy diagnostics from the palette to report it');
  };
  const onError = (e: ErrorEvent) => caught(e.error ?? e.message);
  const onRejection = (e: PromiseRejectionEvent) => caught(e.reason);
  window.addEventListener('error', onError);
  window.addEventListener('unhandledrejection', onRejection);
  return () => {
    window.removeEventListener('error', onError);
    window.removeEventListener('unhandledrejection', onRejection);
  };
}
