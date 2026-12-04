import type { ReactNode } from 'react';
import { isEnabled, runCommand, type CommandRef } from '../commands';
import { Button, ButtonKey, KeyHintLine, Readout, ScreenLayout } from '../ui';
import {
  FolderStep,
  ImportSummary,
  MetadataStep,
  ProgressStep,
  RollStep,
  SetupStep,
} from '../features/import/ImportSteps';
import { ImportSleeve } from '../features/import/ImportSleeve';
import { PageHeader } from '../features/app/PageHeader';
import { StatusLine } from '../features/app/StatusLine';
import { Stepper } from '../features/import/Stepper';
import { bindingsFor, keyLabel } from '../keys/describe';
import { baseName } from '../lib/paths';
import { helpHint, resolveHints, show, type HintSpec } from '../keys/hints';
import { stateScopes, type Scope } from '../keys/scopes';
import { useApp } from '../store/app';
import {
  fastImport,
  IMPORT_STEPS,
  importNext,
  importProgress,
  prevStep,
  stepIndex,
  type ImportState,
  type StepId,
} from '../store/import';
import { useData } from '../store/data';
import { useRoll } from '../store/hooks';

const STEP_VIEWS: Record<StepId, (p: { imp: ImportState }) => ReactNode> = {
  folder: FolderStep,
  roll: RollStep,
  metadata: MetadataStep,
  setup: SetupStep,
  progress: ProgressStep,
};

const STEP_LABELS = IMPORT_STEPS.map((s) => s.label);

const OPTIONS: HintSpec = { keys: ['import.chooseNext', 'import.choosePrevious'], label: 'option' };
const BACK = show('import.back', 'back');

const runnable = (ref: CommandRef, scopes: readonly Scope[]) =>
  bindingsFor([ref], { scopes }).length > 0 &&
  (typeof ref === 'string' ? isEnabled(ref) : isEnabled(ref.command, ref.args));

/** Each step's keys, those that can run now; ↵ is Continue's, on its button. */
const STEP_HINTS: Record<StepId, HintSpec[]> = {
  folder: [
    show('import.chooseFolder', 'choose folder'),
    { keys: ['import.previousFolder', 'import.nextFolder'], family: 'named', label: 'folder beside it' },
    show('import.flipSide', 'other film side'),
    show('import.turnUpsideDown', 'upside down'),
    show('import.changeSetup', 'change setup'),
  ],
  roll: [OPTIONS, BACK],
  metadata: [show('focus.next', 'next field'), BACK],
  setup: [OPTIONS, show('import.flipSide', 'other film side'), BACK],
  progress: [],
};

export function ImportPage() {
  const imp = useApp((s) => s.imp);
  const from = useApp((s) => s.from);
  const target = useRoll(imp.target);
  const { impSet } = useApp.getState();
  const finished = useData((d) => importProgress(imp, d.imports).finished);
  const folder = useData((d) => d.importFolder);
  const view = useData((d) => d.importView);
  const order = useData((d) => d.order);
  const shown = { importFolder: folder, importView: view, order };
  const next = importNext(imp, shown, finished);
  const fast = fastImport(imp, shown);
  const title =
    imp.mode === 'existing' && stepIndex(imp.step) > stepIndex('roll') ? `New scan of ${target?.name ?? ''}` : 'Import';
  const loaded = folder.reading?.path ?? folder.listing?.path;
  // The page's own, those in play now: an overlay's are its own hint line's.
  const scopes = stateScopes({ ...useApp.getState(), overlay: null, failure: null });
  const Step = STEP_VIEWS[imp.step];

  return (
    <ScreenLayout
      label="Import"
      header={
        <PageHeader back={from === 'roll' ? 'Roll page' : 'Library'}>
          <Readout label={title} className="flex-[0_1_auto] pl-1" valueClassName="font-semibold text-fg">
            <span className="min-w-0 truncate">{loaded ? baseName(loaded) : 'No folder yet'}</span>
          </Readout>
          <div className="flex min-w-0 flex-1 items-center justify-end px-3">
            <Stepper
              steps={STEP_LABELS}
              current={stepIndex(imp.step)}
              reach={imp.step === 'progress' ? -1 : fast ? stepIndex('setup') : stepIndex(imp.step) - 1}
              holds={fast ? stepIndex('setup') : undefined}
              onStep={(i) => impSet({ step: IMPORT_STEPS[i].id })}
            />
          </div>
        </PageHeader>
      }
      footer={
        <KeyHintLine
          help={helpHint()}
          hints={resolveHints(
            STEP_HINTS[imp.step].filter((h) => 'keys' in h && runnable(h.keys[0], scopes)),
            scopes,
          )}
          status={<StatusLine />}
        />
      }
    >
      {/* The roll on the carrier, the step on the console beside it: loaded as a scanner loads a roll. */}
      <div className="flex min-h-0 flex-1">
        <ImportSleeve imp={imp} />
        <div
          data-component="ImportConsole"
          className="flex w-sidebar-default flex-none flex-col border-l border-line-subtle bg-panel"
        >
          {/* ↵ in a text field of the step continues, as it does elsewhere on the page. */}
          <div data-key-scope="importForm" className="flex min-h-0 flex-1 flex-col gap-5 overflow-auto px-6 pt-5 pb-6">
            <Step imp={imp} />
          </div>
          {/* Never scrolled away: what ↵ does stays on screen. */}
          <div data-part="actions" className="flex flex-none flex-col gap-3 border-t border-line-subtle px-6 py-3.5">
            {(imp.step === 'setup' || fast) && <ImportSummary imp={imp} />}
            <div className="flex items-center gap-2.5">
              {prevStep(imp.step) && (
                <Button size="32" className="px-3.5" onClick={() => runCommand('import.back')}>
                  Back
                </Button>
              )}
              <div className="flex-1" />
              <Button variant="primary" size="32" disabled={!next.action} onClick={() => runCommand('import.next')}>
                {next.keyed ? `${next.label} ` : next.label}
                {next.keyed && <ButtonKey>{keyLabel('import.next')}</ButtonKey>}
              </Button>
            </div>
          </div>
        </div>
      </div>
    </ScreenLayout>
  );
}
