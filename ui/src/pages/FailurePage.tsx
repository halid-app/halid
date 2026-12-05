// What takes the window when the app can't go on (NFR-REL-03).
import { commandTitle, runCommand, type CommandId } from '../commands';
import { stoppedExportsText } from '../domain/exportJobs';
import { notStartedText } from '../domain/problems';
import { keyLabel } from '../keys/describe';
import { useApp } from '../store/app';
import { useData } from '../store/data';
import type { Failure } from '../store/failure';
import { Button, ButtonKey, CopyableText } from '../ui';

type Words = { title: string; text: string };

const WORDS: { [K in Exclude<Failure['kind'], 'notStarted'>]: Words } = {
  stopped: {
    title: 'Halid stopped after a problem',
    text: 'What was saved is safe: everything up to a moment before. Quit and open Halid again to go on.',
  },
  crashed: {
    title: 'Halid couldn’t show this page',
    text: 'Your work is saved as you go. Reload to go on from the library. If this page comes back, quit and report the problem.',
  },
  start: {
    title: 'Halid couldn’t start',
    text: 'Nothing was changed. Quit and open Halid again.',
  },
};

/** The way on first; a start that failed has no backend to run them. */
const ACTIONS: { [K in Failure['kind']]: readonly CommandId[] } = {
  crashed: ['app.reload', 'app.quit', 'app.copyDiagnostics', 'help.report'],
  stopped: ['app.quit', 'app.copyDiagnostics', 'help.report'],
  notStarted: ['app.quit', 'app.copyDiagnostics', 'help.report'],
  start: [],
};

/** What the page says, and the detail to copy: the error, or the file the start couldn't read. */
const shown = (f: Failure): Words & { detail?: string } =>
  f.kind === 'notStarted'
    ? {
        title: f.why.type === 'alreadyOpen' ? 'Halid is already open' : 'Halid couldn’t start',
        text: notStartedText(f.why),
        detail: f.why.type === 'notStarted' ? f.why.problem.file : undefined,
      }
    : { ...WORDS[f.kind], detail: 'message' in f ? f.message : undefined };

/** `keys`: the key map's keys work here (App's dispatcher listens), so the buttons show them. */
export function FailurePage({ failure, keys = false }: { failure: Failure; keys?: boolean }) {
  const words = shown(failure);
  const log = useApp((s) => s.failureLog);
  const said = useApp((s) => s.toastMsg);
  // The queue as the engine left it: what it reported last.
  const exports = useData((d) => d.exports);
  return (
    <div
      data-component="FailurePage"
      role="alert"
      className="fixed inset-0 flex items-center justify-center bg-app p-8 font-sans text-body text-fg"
    >
      <div className="flex w-130 max-w-full flex-col gap-3">
        <span className="text-dialog-title font-semibold">{words.title}</span>
        <span className="leading-[1.55] text-pretty text-fg-secondary">{words.text}</span>
        {failure.kind === 'stopped' &&
          stoppedExportsText(exports).map((line) => (
            <span key={line} data-part="exports" className="leading-[1.55] text-pretty text-fg-secondary">
              {line}
            </span>
          ))}
        {words.detail && (
          <CopyableText className="font-mono text-small break-words text-fg-soft">{words.detail}</CopyableText>
        )}
        {log && (
          <span className="text-small text-fg-tertiary">
            The log is in <CopyableText className="font-mono break-words text-fg-soft">{log}</CopyableText>
          </span>
        )}
        <div className="flex flex-wrap gap-2 pt-1.5">
          {ACTIONS[failure.kind].map((id, i) => (
            <Button key={id} variant={i ? 'outline' : 'primary'} size="30" onClick={() => runCommand(id)}>
              {commandTitle(id)}
              {keys && <ButtonKey>{keyLabel(id)}</ButtonKey>}
            </Button>
          ))}
        </div>
        {/* What a button did, as the status line says it elsewhere. */}
        <span data-part="message" className="min-h-4 text-small text-fg-secondary">
          {said}
        </span>
      </div>
    </div>
  );
}
