import { useEffect, useRef, useState } from 'react';
import { runCommand } from '../../commands';
import { usePreferenceRows } from '../../controls/live';
import { keyLabel } from '../../keys/describe';
import { useApp } from '../../store/app';
import { useData } from '../../store/data';
import { IDS } from '../../store/dom';
import { Button, ButtonKey } from '../atoms';
import { RadioCard } from '../molecules';
import { DetailControls } from './DetailControls';
import { DialogShell } from './Dialog';

/** Preferences' rows the welcome offers: the key preset, and the keys it gives. */
const PRESET_ROWS = new Set(['keyPreset', 'tone', 'colour']);

function Point({ title, children }: { title: string; children: React.ReactNode }) {
  return (
    <div className="flex flex-col gap-1">
      <span className="font-mono text-label font-semibold tracking-[.16em] text-fg-muted">{title}</span>
      <span className="text-[12.5px] leading-normal text-pretty text-fg-secondary">{children}</span>
    </div>
  );
}

/**
 * Whether Halid tells you about new versions (NFR-DIST-02): asked, never
 * assumed. On a first start neither answer is picked, and no answer leaves
 * it off; opened again from Help, it shows the setting. Saying yes looks
 * once the welcome closes, as a start would.
 */
function NewVersions({ open }: { open: boolean }) {
  const first = useApp((s) => s.welcomeFirst);
  const on = useData((d) => d.preferences?.checkUpdates ?? false);
  const [picked, setPicked] = useState<boolean | null>(null);
  const said = first ? picked : on;
  const wasOpen = useRef(open);
  useEffect(() => {
    if (wasOpen.current && !open && first && picked) void useApp.getState().checkUpdatesAtStart();
    wasOpen.current = open;
  }, [open, first, picked]);
  const say = (yes: boolean) => {
    setPicked(yes);
    void useApp.getState().setPreference('checkUpdates', { type: 'set', value: yes });
  };
  return (
    <div className="flex flex-col gap-2" role="radiogroup" aria-label="New versions">
      <Point title="NEW VERSIONS">
        Tell you when a new version of Halid is out? Halid then asks GitHub once a day, when it opens, and shows what’s
        new. Nothing else is sent, and you can change this in Preferences.
      </Point>
      <div className="grid grid-cols-2 gap-2">
        <RadioCard layout="inline" selected={said === true} onSelect={() => say(true)} title="Yes, tell me" />
        <RadioCard layout="inline" selected={said === false} onSelect={() => say(false)} title="No, thanks" />
      </div>
    </div>
  );
}

/**
 * The first-run welcome (FR-HELP-01): shown once on a first start, and
 * again from Help. What the app does and doesn't, the keyboard and the key
 * preset, the flat-field, whether to hear of new versions, and that it
 * works offline.
 */
export function WelcomeDialog() {
  const open = useApp((s) => s.overlay === 'welcome');
  const rows = usePreferenceRows().filter((r) => PRESET_ROWS.has(r.key));
  const close = () => runCommand('dialog.close');
  return (
    <DialogShell
      open={open}
      onClose={close}
      title="Welcome to Halid"
      focusId={IDS.dialogPrimary.welcome}
      component="WelcomeDialog"
      screenLabel="Welcome"
      className="flex max-h-[calc(100vh-64px)] w-[600px] max-w-[calc(100vw-64px)] flex-col rounded-dialog border border-line bg-panel"
    >
      <div className="flex flex-none items-baseline gap-3 border-b border-line-subtle px-[22px] pt-5 pb-3.5">
        <span className="text-[17px] font-semibold">Welcome to Halid</span>
        <div className="flex-1" />
        <button type="button" onClick={close} className="px-1.5 py-px text-small text-fg-tertiary hover:text-fg">
          Close {keyLabel('dialog.close')}
        </button>
      </div>
      <div className="flex min-h-0 flex-col gap-4 overflow-auto px-[22px] pt-4 pb-5">
        <p className="text-[13px] leading-normal text-pretty text-fg">
          Halid turns film negatives, photographed frame by frame as RAW files, into positives, the way a lab scanner
          does: you go through the roll, accept the frames that look right, and correct the rest.
        </p>
        <Point title="YOUR FILES STAY AS THEY ARE">
          Halid never moves, renames or changes a RAW file. What you do is kept beside them, in a hidden .halid folder,
          and the exports are new files.
        </Point>
        <Point title="MADE FOR THE KEYBOARD">
          The correction keys step density, contrast and colour; {keyLabel('frame.accept', ['scan'])} accepts a frame
          and moves on. Press {keyLabel('shortcuts.toggle')} for every key, where you are, and{' '}
          {keyLabel('palette.open')} for every command.
        </Point>
        <div className="flex flex-col gap-1.5">
          <span className="font-mono text-label font-semibold tracking-[.16em] text-fg-muted">
            YOUR CORRECTION KEYS
          </span>
          <DetailControls rows={rows} labelWidth={110} />
        </div>
        <Point title="A FLAT-FIELD HELPS">
          One frame of just your light, shot once for each setup, evens out the lens and the light towards the corners.
        </Point>
        <NewVersions open={open} />
        <Point title="OFFLINE">Everything runs on this computer. Nothing is sent anywhere unless you send it.</Point>
      </div>
      <div className="flex flex-none items-center gap-2 border-t border-line-subtle px-[22px] py-3">
        <Button size="md" variant="quiet" onClick={() => runCommand('guide.open')}>
          Flat-field guide
        </Button>
        <div className="flex-1" />
        <Button
          id={IDS.dialogPrimary.welcome}
          variant="primary"
          size="lg"
          onClick={() => {
            runCommand('dialog.close');
            runCommand('import.open');
          }}
        >
          Import a roll…
          <ButtonKey>{keyLabel('import.open')}</ButtonKey>
        </Button>
      </div>
    </DialogShell>
  );
}
