import type { FindStage, FindView, FoundRoll } from '../../backend/contract.gen';
import { runCommand } from '../../commands';
import { showDay } from '../../domain/dates';
import { addable, addedText, addLabel, lookingText, underRoot, verdictOf } from '../../domain/find';
import { keyLabel } from '../../keys/describe';
import { useData } from '../../store/data';
import { IDS } from '../../store/dom';
import { stateProblemText } from '../../store/messages';
import { Badge, Button, ButtonKey, CopyableText } from '../../ui';
import { SheetDialog } from '../app/SheetDialog';

/** Every scan under a folder (FR-LIB-15): what was found, and what Add would do with each. */
export function FindScansDialog() {
  const find = useData((d) => d.find);
  const stage = find?.stage;
  return (
    <SheetDialog
      overlay="findScans"
      when={!!find}
      title="Find scans"
      aside={
        find && (
          <CopyableText className="min-w-0 truncate font-mono text-small text-fg-tertiary">{find.root}</CopyableText>
        )
      }
      component="FindScansDialog"
      screenLabel="Find scans"
      className="max-h-[min(--spacing(190),100%)] w-170"
      actions={
        stage?.type === 'found' &&
        addable(find) && (
          <Button variant="primary" size="30" onClick={() => runCommand('find.add')}>
            {addLabel(stage)} <ButtonKey>{keyLabel('find.add')}</ButtonKey>
          </Button>
        )
      }
    >
      {/* Focused, so ↑ ↓ and the page keys scroll it. */}
      <div
        id={IDS.dialogPrimary.findScans}
        tabIndex={0}
        role="region"
        aria-label="What was found"
        className="flex min-h-0 flex-col gap-4 overflow-auto px-5.5 pt-4 pb-6 text-control leading-normal outline-none"
      >
        {find && <StageText find={find} />}
      </div>
    </SheetDialog>
  );
}

function StageText({ find: { root, stage } }: { find: FindView }) {
  switch (stage.type) {
    case 'looking':
      return (
        <div data-part="looking" className="flex flex-col gap-1">
          <span>Looking for folders with Halid settings, in every folder under this one…</span>
          <span className="text-fg-tertiary tabular-nums">{lookingText(stage)}</span>
        </div>
      );
    case 'found':
      return <Found root={root} stage={stage} />;
    case 'adding':
      return <span data-part="adding">Adding the scans found…</span>;
    case 'added':
      return <span data-part="added">{addedText(stage)}</span>;
  }
}

function Found({ root, stage }: { root: string; stage: Extract<FindStage, { type: 'found' }> }) {
  if (!stage.rolls.length && !stage.unreadable.length)
    return (
      <span data-part="none" className="text-pretty text-fg-secondary">
        No folders with Halid settings here. Halid keeps a roll’s settings in a hidden .halid folder beside its RAW
        files; a folder of RAW files without one is brought in with Import a roll…
      </span>
    );
  return (
    <>
      <span className="text-pretty text-fg-secondary">
        Looked in {stage.looked} folders. Add brings the scans in with the settings they were saved with, each in its
        roll. Nothing is added until you say.
      </span>
      {stage.rolls.map((roll, i) => (
        <RollFound key={roll.roll ?? `own-${i}`} root={root} roll={roll} />
      ))}
      {stage.unreadable.length > 0 && (
        <div data-part="unreadable" className="flex flex-col gap-1.5">
          <span className="font-medium">Can’t be read, so left as they are</span>
          {stage.unreadable.map((u) => (
            <div key={u.path} className="flex flex-col gap-0.5">
              <span className="font-mono text-meta">{underRoot(root, u.path)}</span>
              <span className="text-small text-fg-tertiary">{stateProblemText(u.problem)}</span>
            </div>
          ))}
        </div>
      )}
    </>
  );
}

function RollFound({ root, roll }: { root: string; roll: FoundRoll }) {
  return (
    <div data-component="FoundRoll" className="flex flex-col gap-1.5">
      <span className="flex items-center gap-2">
        <span className="font-medium">{roll.name || 'Roll'}</span>
        {roll.inLibrary && (
          <Badge tone="info" size="sm">
            IN LIBRARY
          </Badge>
        )}
      </span>
      <div className="flex flex-col gap-1.5 rounded-control border border-line-card px-3 py-2.5">
        {roll.scans.map((s) => {
          const { badge, text, acts } = verdictOf(s.verdict);
          return (
            <div
              key={s.path}
              data-component="FoundScan"
              className="grid grid-cols-[--spacing(19)_minmax(0,1fr)] gap-x-3"
            >
              <Badge tone={acts ? 'bright' : 'info'} size="sm">
                {badge}
              </Badge>
              <span className="flex min-w-0 flex-col gap-0.5">
                <span className="truncate font-mono text-meta" title={s.path}>
                  {underRoot(root, s.path)}
                </span>
                <span className="text-small text-fg-tertiary">
                  {s.frames} frames{s.scanned ? ` · scanned ${showDay(s.scanned)}` : ''}
                  {text ? ` · ${text}` : ''}
                </span>
              </span>
            </div>
          );
        })}
      </div>
    </div>
  );
}
