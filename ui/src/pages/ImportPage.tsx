import type { ReactNode } from 'react';
import { runCommand } from '../commands';
import { Button, ScreenLayout } from '../ui';
import { FolderStep, MetadataStep, ProgressStep, RollStep, SetupStep } from '../features/import/ImportSteps';
import { PageHeader } from '../features/app/PageHeader';
import { Stepper } from '../features/import/Stepper';
import { keyLabel } from '../keys/describe';
import { cn } from '../lib/cn';
import { useApp } from '../store/app';
import {
  foundSettings,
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

export function ImportPage() {
  const imp = useApp((s) => s.imp);
  const from = useApp((s) => s.from);
  const target = useRoll(imp.target);
  const { back, impSet } = useApp.getState();
  const finished = useData((d) => importProgress(imp, d.imports).finished);
  const folder = useData((d) => d.importFolder);
  const found = useData((d) => foundSettings(d.importFolder.listing, d.rolls).kind);
  const next = importNext(imp, folder, found, finished);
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
    >
      <div className="flex min-h-0 flex-1">
        <Stepper
          steps={STEP_LABELS}
          current={stepIndex(imp.step)}
          canRevisit={imp.step !== 'progress'}
          onStep={(i) => impSet({ step: IMPORT_STEPS[i].id })}
        />
        <div className="flex-1 overflow-auto px-10 pt-8 pb-[60px]">
          <div className="flex max-w-[760px] flex-col gap-5">
            <Step imp={imp} />
            <div className="flex gap-2.5 border-t border-line-subtle pt-3">
              {prevStep(imp.step) && (
                <Button size="32" className="px-3.5" onClick={() => runCommand('import.back')}>
                  Back
                </Button>
              )}
              <div className="flex-1" />
              <Button
                variant="primary"
                size="32"
                disabled={next.blocked}
                className={cn(!next.action && 'bg-press text-fg-muted')}
                onClick={() => runCommand('import.next')}
              >
                {next.keyed ? `${next.label}  ${keyLabel('import.next')}` : next.label}
              </Button>
            </div>
          </div>
        </div>
      </div>
    </ScreenLayout>
  );
}
