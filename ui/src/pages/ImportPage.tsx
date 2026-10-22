import { runCommand } from '../commands';
import { Button } from '../components/atoms';
import {
  FolderStep,
  MetadataStep,
  PageHeader,
  ProgressStep,
  RollStep,
  SetupStep,
  Stepper,
} from '../components/organisms';
import { ScreenLayout } from '../components/templates/ScreenLayout';
import { keyLabel } from '../keys/describe';
import { cn } from '../lib/cn';
import { useApp } from '../store/app';
import { foundSettings, importProgress } from '../store/import';
import { useData } from '../store/data';
import { useRoll } from '../store/hooks';

const STEPS = ['Folder', 'Roll', 'Metadata', 'Scan setup', 'Import'] as const;

export function ImportPage() {
  const imp = useApp((s) => s.imp);
  const from = useApp((s) => s.from);
  const target = useRoll(imp.target);
  const { back, impSet } = useApp.getState();
  const next = keyLabel('import.next');
  const finished = useData((d) => importProgress(imp, d.imports).finished);
  const found = useData((d) => foundSettings(imp.listing, d.rolls).kind);
  const importing = imp.step === 4 && !finished;
  // A folder with settings (#228): imported with them at once, or not at all.
  const blocked = imp.step === 0 && (found === 'inLibrary' || found === 'blocked');
  const nextLabel =
    imp.step === 0
      ? imp.listing
        ? found === 'saved' && imp.existing === 'keep'
          ? `Import with its settings  ${next}`
          : `Continue  ${next}`
        : 'Choose folder…'
      : imp.step === 3
        ? `Start import  ${next}`
        : imp.step === 4
          ? !importing
            ? imp.mode === 'new'
              ? `Open roll  ${next}`
              : `Go to roll page  ${next}`
            : 'Importing…'
          : `Continue  ${next}`;
  const title = imp.mode === 'existing' && imp.step > 1 ? `New scan of ${target?.name ?? ''}` : 'Import';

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
        <Stepper steps={STEPS} current={imp.step} canRevisit={imp.step < 4} onStep={(step) => impSet({ step })} />
        <div className="flex-1 overflow-auto px-10 pt-8 pb-[60px]">
          <div className="flex max-w-[760px] flex-col gap-5">
            {imp.step === 0 && <FolderStep imp={imp} />}
            {imp.step === 1 && <RollStep imp={imp} />}
            {imp.step === 2 && <MetadataStep imp={imp} />}
            {imp.step === 3 && <SetupStep imp={imp} />}
            {imp.step === 4 && <ProgressStep imp={imp} />}
            <div className="flex gap-2.5 border-t border-line-subtle pt-3">
              {imp.step > 0 && imp.step < 4 && (
                <Button size="xl" className="px-3.5" onClick={() => runCommand('import.back')}>
                  Back
                </Button>
              )}
              <div className="flex-1" />
              <Button
                variant="primary"
                size="xl"
                disabled={blocked}
                className={cn((importing || blocked) && 'bg-press text-fg-muted')}
                onClick={() => runCommand('import.next')}
              >
                {nextLabel}
              </Button>
            </div>
          </div>
        </div>
      </div>
    </ScreenLayout>
  );
}
