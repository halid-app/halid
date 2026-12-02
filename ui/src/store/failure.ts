// When something goes wrong (NFR-REL-03): the log (FR-HELP-04) and the status line, or the whole window when the app can't go on.
import { backend, EngineStopped } from '../backend';
import type { NotStarted } from '../backend/client';
import { diagnosticsText } from '../domain/diagnostics';
import { keyLabel } from '../keys/describe';
import { useData } from './data';
import type { SliceHost } from './slice';

/** What took the window: the engine stopped, the UI hit an error it can't draw past, or the start failed. */
export type Failure =
  | { kind: 'stopped' }
  | { kind: 'crashed'; message: string }
  | { kind: 'start'; message: string }
  | { kind: 'notStarted'; why: NotStarted };

export interface FailureState {
  failure: Failure | null;
  /** Where the log is, once the shell has said. */
  failureLog: string | null;
}

export const initialFailure = (): FailureState => ({ failure: null, failureLog: null });

export interface FailureActions {
  fail(failure: Failure): void;
  /** The version, OS, GPU, camera and log's path, to the clipboard. */
  copyDiagnostics(): Promise<void>;
}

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
      // The shell knows it without the engine; a start that failed may have no shell to ask.
      void Promise.resolve()
        .then(() => backend().platform.appInfo())
        .then(
          (info) => host.set({ failureLog: info.logPath }),
          () => {},
        );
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

export const errorLine = (e: unknown) => (e instanceof Error ? (e.stack ?? `${e.name}: ${e.message}`) : String(e));

/** An error thrown outside React, or a promise rejected unhandled: logged and told; the engine stopping takes the window. */
export function catchFailures(fail: (f: Failure) => void, toast: (msg: string) => void) {
  const caught = (e: unknown) => {
    if (e instanceof EngineStopped) return fail({ kind: 'stopped' });
    backend().platform.log(errorLine(e));
    toast(`Something went wrong — it’s in the log. Report it from Help, ${keyLabel('help.open')}`);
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
