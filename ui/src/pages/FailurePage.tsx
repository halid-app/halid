// What takes the window when the app can't go on (NFR-REL-03): the engine
// stopped, the UI hit an error it can't draw past, or the start failed. It
// says what happened, that saved work is safe, and what to do; and offers
// what a bug report needs.
import type { NotStarted } from '../backend/client';
import { notStartedText } from '../domain/problems';
import { Button, CopyableText } from '../ui';
import type { Failure } from '../store/failure';

export type Fatal = Failure | { kind: 'start'; message: string } | { kind: 'notStarted'; why: NotStarted };

type Words = { title: string; text: string };

const WORDS: { [K in Exclude<Fatal['kind'], 'notStarted'>]: Words } = {
  stopped: {
    title: 'Halid stopped after a problem',
    text: 'What was saved is safe: everything up to a moment before. Quit and open Halid again to go on.',
  },
  crashed: {
    title: 'Something went wrong drawing this page',
    text: 'Your work is saved as you go. Reload the window to go on: it opens where you were.',
  },
  start: {
    title: 'Halid couldn’t start',
    text: 'Nothing was changed. Quit and open Halid again; if it happens again, the log says why.',
  },
};

/** What the page says, and the detail to copy: the error, or the file the start couldn't read. */
const shown = (f: Fatal): Words & { detail?: string } =>
  f.kind === 'notStarted'
    ? {
        title: f.why.type === 'alreadyOpen' ? 'Halid is already open' : 'Halid couldn’t start',
        text: notStartedText(f.why),
        detail: f.why.type === 'notStarted' ? f.why.problem.file : undefined,
      }
    : { ...WORDS[f.kind], detail: 'message' in f ? f.message : undefined };

/**
 * The window, taken by a failure. `copyDiagnostics` and `quit` are there
 * once the backend is: a start that failed may have none.
 */
export function FailurePage({
  failure,
  copyDiagnostics,
  quit,
}: {
  failure: Fatal;
  copyDiagnostics?: () => void;
  quit?: () => void;
}) {
  const words = shown(failure);
  return (
    <div
      data-component="FailurePage"
      role="alert"
      className="fixed inset-0 flex items-center justify-center bg-app p-8 font-sans text-body text-fg"
    >
      <div className="flex w-130 max-w-full flex-col gap-3">
        <span className="text-dialog-title font-semibold">{words.title}</span>
        <span className="leading-[1.55] text-pretty text-fg-secondary">{words.text}</span>
        {words.detail && (
          <CopyableText className="font-mono text-small break-words text-fg-soft">{words.detail}</CopyableText>
        )}
        <div className="flex gap-2 pt-1.5">
          {failure.kind === 'crashed' ? (
            <Button variant="primary" size="30" onClick={() => location.reload()}>
              Reload
            </Button>
          ) : (
            quit && (
              <Button variant="primary" size="30" onClick={quit}>
                Quit
              </Button>
            )
          )}
          {copyDiagnostics && (
            <Button variant="outline" size="30" onClick={copyDiagnostics}>
              Copy diagnostics
            </Button>
          )}
        </div>
      </div>
    </div>
  );
}
