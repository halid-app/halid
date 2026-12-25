import { useEffect, useRef, useState } from 'react';
import { runCommand } from '../../commands';
import { usePreferenceRows } from '../../controls/live';
import { key, keyLabel } from '../../keys/describe';
import { useApp } from '../../store/app';
import { useData } from '../../store/data';
import { IDS } from '../../store/dom';
import { Button, ButtonKey, KeyText, CapsLabel, RadioCards } from '../../ui';
import { DetailControls } from '../controls/DetailControls';
import { SheetDialog } from '../app/SheetDialog';
import { closeDialog } from '../app/Dialog';

const PRESET_ROWS = new Set(['keyPreset', 'keyDeck']);

function Point({ title, children }: { title: string; children: React.ReactNode }) {
  return (
    <div className="flex flex-col gap-1">
      <CapsLabel>{title}</CapsLabel>
      <span className="text-control leading-normal text-pretty text-fg-secondary">{children}</span>
    </div>
  );
}

const ANSWERS = [
  { value: true, title: 'Yes, tell me' },
  { value: false, title: 'No, thanks' },
];

/** Asked, never assumed (NFR-DIST-02); saying yes looks once the welcome closes, as a start would. */
function NewVersions({ open }: { open: boolean }) {
  const first = useApp((s) => s.welcomeFirst);
  const on = useData((d) => d.preferences?.checkUpdates ?? false);
  const [picked, setPicked] = useState<boolean | null>(null);
  const said = first ? picked : on;
  const wasOpen = useRef(open);
  useEffect(() => {
    if (wasOpen.current && !open && first && picked) void useApp.getState().lookForUpdates();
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
        new. Nothing else is sent, and you can change this in Preferences ({keyLabel('prefs.open')}).
      </Point>
      <div className="grid grid-cols-2 gap-2">
        <RadioCards layout="inline" options={ANSWERS} value={said} onChange={say} />
      </div>
    </div>
  );
}

/** The first-run welcome (FR-HELP-01): once on a first start, and again from Help. */
export function WelcomeDialog() {
  const open = useApp((s) => s.overlay === 'welcome');
  const rows = usePreferenceRows().filter((r) => PRESET_ROWS.has(r.key));
  const updatable = useApp((s) => s.updatable);
  return (
    <SheetDialog
      overlay="welcome"
      title="Welcome to Halid"
      component="WelcomeDialog"
      screenLabel="Welcome"
      className="w-150"
    >
      <div className="flex min-h-0 flex-col gap-4 overflow-auto px-5.5 pt-4 pb-5">
        <p className="text-body leading-normal text-pretty text-fg">
          Halid turns film negatives, photographed frame by frame as RAW files, into positives, the way a lab scanner
          does: you go through the roll, accept the frames that look right, and correct the rest.
        </p>
        <Point title="YOUR FILES STAY AS THEY ARE">
          Halid never moves, renames or changes a RAW file. What you do is kept beside them, in a hidden .halid folder,
          and the exports are new files.
        </Point>
        <Point title="MADE FOR THE KEYBOARD">
          <KeyText
            text={[
              'The correction keys step density, contrast and colour; ',
              key('frame.accept', ['scan']),
              ' accepts a frame and moves on. Press ',
              key('shortcuts.toggle'),
              ' for every key, where you are, and ',
              key('palette.open'),
              ' for every command.',
            ]}
          />
        </Point>
        <div className="flex flex-col gap-1.5">
          <CapsLabel>YOUR CORRECTION KEYS</CapsLabel>
          <DetailControls rows={rows} labelWidth="basis-27.5" />
        </div>
        <Point title="A FLAT-FIELD HELPS">
          One frame of just your light, shot once for each setup, evens out the lens and the light towards the corners.
        </Point>
        {updatable && <NewVersions open={open} />}
        <Point title="OFFLINE">Everything runs on this computer. Nothing is sent anywhere unless you send it.</Point>
      </div>
      <div className="flex flex-none items-center gap-2 border-t border-line-subtle px-5.5 py-3">
        <Button size="28" variant="quiet" onClick={() => runCommand('guide.open')}>
          Flat-field guide
        </Button>
        <div className="flex-1" />
        <Button
          id={IDS.dialogPrimary.welcome}
          variant="primary"
          size="30"
          onClick={() => {
            closeDialog();
            runCommand('import.open');
          }}
        >
          Import a roll…
          <ButtonKey>{keyLabel('import.open')}</ButtonKey>
        </Button>
      </div>
    </SheetDialog>
  );
}
