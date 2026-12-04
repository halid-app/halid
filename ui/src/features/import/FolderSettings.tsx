// The settings a folder to import already has (FR-IMP-09): one table says each kind's notice and question.
import type { ReactNode } from 'react';
import type { FoundSettings, SettingsAnswer } from '../../backend/contract.gen';
import { showDay, showMoment } from '../../domain/dates';
import { useApp } from '../../store/app';
import { useData } from '../../store/data';
import { foundSettings, settingsAnswers, type ImportState } from '../../store/import';
import { stateProblemText } from '../../store/messages';
import { Badge, CopyableText } from '../../ui';
import type { CommandId } from '../../commands';
import { cancel, ConfirmDialog, type DialogAction } from '../app/ConfirmDialog';
import { Notice, type NoticeTone } from './Notice';

type Kind = FoundSettings['type'];
type Of<K extends Kind> = Extract<FoundSettings, { type: K }>;

/** Where starting over moves a folder's settings, beside its RAW files, by the name the core gives them. */
const asideAt = (name: string | null | undefined) => `.halid.${name ?? ''}`;

interface Said {
  /** The folder step's notice label, and the dialog's badge. */
  label: string;
  /** Blocking: Continue is off. */
  tone: NoticeTone;
  notice: ReactNode;
  /** The question, when the settings take an answer (`settingsAnswers`). */
  ask?: { heading: string; text: ReactNode; details?: [string, string][] };
}

/** Each answer's button: the main one runs as ↵ does, the others by their own keys. */
const BUTTONS = {
  keep: { label: 'Keep its settings', command: 'importSettings.keep' },
  startOver: { label: 'Start over', command: 'importSettings.startOver' },
  openRoll: { label: 'Open its roll page', command: 'importSettings.openRoll' },
  newVariant: { label: 'New variant from auto', command: 'importSettings.newVariant' },
} as const satisfies Record<SettingsAnswer, { label: string; command: CommandId }>;

function buttons(answers: readonly SettingsAnswer[]): DialogAction[] {
  const [main, ...others] = answers;
  if (!main) return [];
  return [
    cancel(),
    ...others.map((a): DialogAction => ({ ...BUTTONS[a], variant: 'outline' })),
    { label: BUTTONS[main].label, command: 'importSettings.main', primary: true },
  ];
}

const SAID: { [K in Kind]: (s: Of<K>, rollName: string, aside: string) => Said } = {
  saved: ({ scan, saved }, _, aside) => ({
    label: 'HALID SETTINGS',
    tone: 'info',
    notice: (
      <>
        This folder was imported before, as {scan.roll ?? 'a roll'}. Continue asks whether to keep its settings or start
        over.
      </>
    ),
    ask: {
      heading: 'This folder was imported before',
      details: [
        ['Roll', scan.roll ?? '—'],
        ['Frames', String(scan.files)],
        ...(scan.scanned ? [['Scanned', showDay(scan.scanned)] as [string, string]] : []),
        ...(saved !== null ? [['Last saved', showMoment(saved)] as [string, string]] : []),
      ],
      text: (
        <>
          Keep its settings, and the roll comes back as it was: every frame’s corrections and states, and its variants.
          Or start over, and it’s imported as new: they’re moved aside to {aside} beside the RAW files, nothing deleted.
        </>
      ),
    },
  }),
  inLibrary: (_, rollName) => ({
    label: 'IN YOUR LIBRARY',
    tone: 'info',
    notice: <>This folder is already in your library, as {rollName}.</>,
    ask: {
      heading: `Already in your library, as ${rollName}`,
      text: (
        <>
          Its settings are the ones you work on, from its roll page. To start its frames over from auto, make a new
          variant: the variants it has stay as they are.
        </>
      ),
    },
  }),
  damaged: ({ problem }, _, aside) => ({
    label: 'SETTINGS DAMAGED',
    tone: 'warn',
    notice: <>{stateProblemText(problem)}. Continue asks whether to start over.</>,
    ask: {
      heading: 'This folder’s settings can’t be read',
      text: (
        <>
          {stateProblemText(problem)}. Start over to import it as new: its settings are moved aside to {aside} beside
          the RAW files, nothing deleted.
        </>
      ),
    },
  }),
  blocked: ({ problem }) => ({ label: 'CAN’T IMPORT', tone: 'blocking', notice: <>{stateProblemText(problem)}.</> }),
};

const said = (s: FoundSettings, rollName: string, aside = '') =>
  (SAID[s.type] as (s: FoundSettings, r: string, a: string) => Said)(s, rollName, aside);

/** As the library names the roll now. */
function useRollName(s: FoundSettings | null) {
  return useData((d) => (s?.type === 'inLibrary' ? (d.rolls[s.roll]?.name ?? '') : ''));
}

export function FolderSettingsNotice({ settings }: { settings: FoundSettings }) {
  const { label, tone, notice } = said(settings, useRollName(settings));
  return (
    <Notice label={label} tone={tone}>
      {notice}
    </Notice>
  );
}

/** Asked before anything changes: once a folder chosen on purpose is read, or at Continue. */
export function FolderSettingsDialog() {
  const listing = useData((d) => d.importFolder.listing);
  const onImport = useApp((s) => s.screen === 'import');
  const found = foundSettings(listing);
  const rollName = useRollName(found);
  const ask = found && said(found, rollName, asideAt(listing?.setAsideAs));
  const answers = settingsAnswers(listing);
  return (
    <ConfirmDialog
      overlay="importSettings"
      when={onImport && answers.length > 0}
      title={ask?.ask?.heading ?? ''}
      badge={
        <Badge tone="bright" size="md">
          {ask?.label}
        </Badge>
      }
      text={ask?.ask?.text}
      width="w-140"
      component="FolderSettingsDialog"
      actions={buttons(answers)}
    >
      <div className="grid grid-cols-[var(--spacing-fact-label)_minmax(0,1fr)] gap-x-3 gap-y-1.5 text-control leading-normal">
        {ask?.ask?.details?.map(([k, v]) => (
          <span key={k} className="contents">
            <span className="text-fg-tertiary">{k}</span>
            <span>{v}</span>
          </span>
        ))}
        <span className="text-fg-tertiary">Folder</span>
        <CopyableText className="font-mono text-fg-secondary">{listing?.path}</CopyableText>
      </div>
    </ConfirmDialog>
  );
}

/** Once starting over was chosen, on the folder step and the last: said before the import does it. */
export function StartOverNotice({ imp }: { imp: ImportState }) {
  const aside = useData((d) => d.importFolder.listing?.setAsideAs);
  if (imp.settings !== 'startOver' || !aside) return null;
  return (
    <Notice label="STARTING OVER" tone="info">
      When the import starts, this folder’s settings are moved aside to {asideAt(aside)} beside its RAW files. Nothing
      is deleted.
    </Notice>
  );
}
