import type { ReactNode } from 'react';
import { isEnabled, runCommand, type CommandRef } from '../commands';
import { Button, ButtonKey, KeyHintLine, ScreenLayout } from '../ui';
import {
  FolderStep,
  ImportSummary,
  MetadataStep,
  ProgressStep,
  RollStep,
  SetupStep,
} from '../features/import/ImportSteps';
import { PageHeader } from '../features/app/PageHeader';
import { Stepper } from '../features/import/Stepper';
import { keyLabel } from '../keys/describe';
import { helpHint, resolveHints, show, type HintSpec } from '../keys/hints';
import { SCREEN_SCOPES } from '../keys/scopes';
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

const runnable = (ref: CommandRef) => (typeof ref === 'string' ? isEnabled(ref) : isEnabled(ref.command, ref.args));

/** Each step's keys, those that can run now; ↵ is Continue's, on its button. */
const STEP_HINTS: Record<StepId, HintSpec[]> = {
  folder: [
    show('import.chooseFolder', 'choose folder'),
    { keys: ['import.previousFolder', 'import.nextFolder'], family: 'named', label: 'folder beside it' },
    show('import.flipSide', 'other film side'),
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
  const { back, impSet } = useApp.getState();
  const finished = useData((d) => importProgress(imp, d.imports).finished);
  const folder = useData((d) => d.importFolder);
  const view = useData((d) => d.importView);
  const order = useData((d) => d.order);
  const shown = { importFolder: folder, importView: view, order };
  const next = importNext(imp, shown, finished);
  const fast = fastImport(imp, shown);
  const title =
    imp.mode === 'existing' && stepIndex(imp.step) > stepIndex('roll') ? `New scan of ${target?.name ?? ''}` : 'Import';
  const Step = STEP_VIEWS[imp.step];

  return (
    <ScreenLayout
      label="Import"
      header={
        <PageHeader
          backLabel={from === 'roll' ? 'Roll' : 'Library'}
          onBack={back}
          title={<span className="text-heading font-semibold">{title}</span>}
        />
      }
      footer={
        <KeyHintLine
          help={helpHint()}
          hints={resolveHints(
            STEP_HINTS[imp.step].filter((h) => 'keys' in h && runnable(h.keys[0])),
            SCREEN_SCOPES.import,
          )}
        />
      }
    >
      <div className="flex min-h-0 flex-1">
        <Stepper
          steps={STEP_LABELS}
          current={stepIndex(imp.step)}
          reach={imp.step === 'progress' ? -1 : fast ? stepIndex('setup') : stepIndex(imp.step) - 1}
          onStep={(i) => impSet({ step: IMPORT_STEPS[i].id })}
        />
        <div className="flex min-w-0 flex-1 flex-col">
          {/* ↵ in a text field of the step continues, as it does elsewhere on the page. */}
          <div data-key-scope="importForm" className="min-h-0 flex-1 overflow-auto px-10 pt-8 pb-6">
            <div className="flex max-w-190 flex-col gap-5">
              <Step imp={imp} />
            </div>
          </div>
          {/* Never scrolled away: what ↵ does stays on screen. */}
          <div data-part="actions" className="flex-none px-10">
            <div className="flex max-w-190 items-center gap-2.5 border-t border-line-subtle py-3">
              {prevStep(imp.step) && (
                <Button size="32" className="px-3.5" onClick={() => runCommand('import.back')}>
                  Back
                </Button>
              )}
              <div className="min-w-0 flex-1">{(imp.step === 'setup' || fast) && <ImportSummary imp={imp} />}</div>
              <Button
                variant="primary"
                size="32"
                disabled={!next.action}
                className="disabled:bg-press disabled:text-fg-muted"
                onClick={() => runCommand('import.next')}
              >
                {next.label}
                {next.keyed && <ButtonKey>{keyLabel('import.next')}</ButtonKey>}
              </Button>
            </div>
          </div>
        </div>
      </div>
    </ScreenLayout>
  );
}
