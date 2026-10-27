// Help (§6.13): what it lists, and Report a problem's page. Nothing is sent
// on its own: the report opens in the browser for the user to read and send
// (NFR-PRIV-01).
import type { CommandId } from '../commands';

/** The issue tracker's new-issue page: the one URL the app may open (app/capabilities). */
export const ISSUES_NEW = 'https://github.com/halid-app/halid/issues/new';

/** Help's entries, in its order, each a command. */
export const HELP_ENTRIES: readonly { label: string; command: CommandId; note: string }[] = [
  { label: 'Flat-field guide', command: 'guide.open', note: 'How to shoot the frame that evens out your light' },
  { label: 'Keyboard shortcuts', command: 'shortcuts.toggle', note: 'Every key, where you are first' },
  { label: 'Welcome', command: 'welcome.open', note: 'What Halid does, and the key preset' },
  { label: 'What’s new', command: 'whatsNew.open', note: 'The changes in each release' },
  { label: 'Copy diagnostics', command: 'app.copyDiagnostics', note: 'For a report: the version, the OS, the GPU' },
  { label: 'Report a problem…', command: 'help.report', note: 'A new issue in the browser, with the diagnostics' },
  { label: 'Third-party licences', command: 'help.licences', note: 'The software Halid is built with' },
  { label: 'Check for updates…', command: 'updates.check', note: 'Look for a newer release now' },
];

/** Report a problem's page: a new issue, its form started, the diagnostics in it. */
export function reportUrl(diagnostics: string): string {
  const body = [
    '**What happened?**',
    '',
    '',
    '**What did you expect?**',
    '',
    '',
    '**Steps to reproduce**',
    '',
    '',
    '<details><summary>Diagnostics</summary>',
    '',
    '```',
    diagnostics,
    '```',
    '</details>',
  ].join('\n');
  return `${ISSUES_NEW}?body=${encodeURIComponent(body)}`;
}
