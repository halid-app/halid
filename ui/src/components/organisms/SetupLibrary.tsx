// The scan-setup library (FR-LENS-02, -03; the handoff's `SetupLibrary`):
// the setups, the last used first, and the selected one's fields and
// flat-field. Opened to look, or to pick a setup for an import or a scan.
import type { SetupView } from '../../backend/contract.gen';
import {
  candidateLines,
  deleteText,
  fileName,
  flatProblems,
  flatStatus,
  k1Text,
  magnificationText,
  MIRRORED_HINT,
  MIRRORED_OPTIONS,
  parseNumber,
  setupSub,
  usageText,
  warnedStatus,
  type FlatStatus,
  type Flats,
} from '../../domain/setups';
import { useDraft } from '../../hooks/useDraft';
import { keyLabel } from '../../keys/describe';
import { show, type HintSpec } from '../../keys/hints';
import { cn } from '../../lib/cn';
import { useApp } from '../../store/app';
import { useData } from '../../store/data';
import { IDS } from '../../store/dom';
import { Button, ButtonKey, Segmented, TextField } from '../atoms';
import { LibraryRow } from '../molecules';
import { LibraryDetail, LibraryDialog } from '../templates/LibraryDialog';

const app = () => useApp.getState();

/** The footer's keys: ↵ uses the setup when the library was opened to pick one. */
const hints = (pick: boolean): HintSpec[] => [
  { keys: ['setups.up', 'setups.down'], label: 'choose' },
  show('setups.enter', pick ? 'use' : 'edit name'),
  show('focus.next', 'fields'),
  show('dialog.close', 'close'),
];

/** A flat-field's badge: the bad ones inverted. */
function FlatBadge({ status, prefix = '' }: { status: FlatStatus | 'CHECKED'; prefix?: string }) {
  const bad = status === 'CLIPPED' || status === 'UNDEREXPOSED' || status === 'MISSING';
  return (
    <span
      className={cn(
        'inline-flex h-4 flex-none items-center justify-self-end rounded-badge border px-[5px] font-mono text-[9px] leading-none font-semibold tracking-[.08em]',
        bad ? 'border-fg bg-fg text-app' : 'border-line-badge',
        !bad && (status === 'NONE' ? 'text-fg-tertiary' : 'text-fg-secondary'),
      )}
    >
      {prefix}
      {status}
    </span>
  );
}

function SetupRow({ s, first, selected, flats }: { s: SetupView; first: boolean; selected: boolean; flats: Flats }) {
  const pick = useApp((st) => !!st.setupLib?.pickFor);
  return (
    <LibraryRow
      id={`setup-${s.id}`}
      selected={selected}
      component="SetupRow"
      onClick={() => app().selectSetup(s.id)}
      onDoubleClick={() => pick && app().pickSetup(s.id)}
      className="grid-cols-[12px_minmax(0,1fr)_auto]"
    >
      <span className="truncate text-[13px] font-medium">{s.name}</span>
      <FlatBadge status={flatStatus(s.flatField, flats)} prefix="FLAT · " />
      <span className="col-[2/4] truncate text-small text-fg-tertiary">{setupSub(s)}</span>
      <span className="col-[2/4] flex items-center gap-2 font-mono text-[11.5px] text-fg-muted">
        {usageText(s)}
        {first && s.lastUsed && (
          <span className="rounded-badge border border-line-strong px-1 py-px text-[9px] font-semibold tracking-[.08em] text-fg-secondary">
            LAST USED
          </span>
        )}
      </span>
    </LibraryRow>
  );
}

/**
 * A field of the selected setup: what's typed shows until it's left, and
 * goes to the backend as it's typed when it reads as a value.
 */
function SetupField({
  label,
  value,
  parse,
  commit,
  id = label,
  mono,
}: {
  label: string;
  value: string;
  parse?: (text: string) => boolean;
  commit: (text: string) => void;
  id?: string;
  mono?: boolean;
}) {
  const { field } = useDraft(value, (text) => {
    if (!parse || parse(text)) commit(text);
  });
  return (
    <>
      <label htmlFor={id} className="text-[12.5px] text-fg-tertiary">
        {label}
      </label>
      <TextField id={id} mono={mono} {...field} className={cn('h-[30px]', mono ? 'w-[110px]' : 'text-[13px]')} />
    </>
  );
}

function SetupDetail({ s, flats }: { s: SetupView; flats: Flats }) {
  const lib = useApp((st) => st.setupLib);
  const status = flatStatus(s.flatField, flats);
  const problems = flatProblems(status, s.flatField, flats);
  const candidate = lib?.candidate?.setup === s.id ? lib.candidate : null;
  const armed = lib?.armed === s.id;
  // A name another setup has, or none, waits until it's typed through.
  const quiet = { nameTaken: null, emptyName: null };
  return (
    <LibraryDetail
      fields={
        <>
          <SetupField
            id={IDS.setupName}
            label="Name"
            value={s.name}
            commit={(name) => void app().updateSetup({ name }, quiet)}
          />
          <SetupField label="Lens" value={s.lens ?? ''} commit={(lens) => void app().updateSetup({ lens })} />
          <SetupField
            label="Magnification"
            mono
            value={magnificationText(s.magnification)}
            parse={(t) => !t.trim() || parseNumber(t) !== null}
            commit={(t) => void app().updateSetup({ magnification: parseNumber(t) ?? 0 })}
          />
          <SetupField
            label="Distortion k1"
            mono
            value={k1Text(s.k1)}
            parse={(t) => parseNumber(t) !== null}
            commit={(t) => void app().updateSetup({ k1: parseNumber(t)! })}
          />
          <span className="text-[12.5px] text-fg-tertiary">Mirrored</span>
          <Segmented
            size="lg"
            options={MIRRORED_OPTIONS}
            value={s.mirrored ? 'yes' : 'no'}
            onChange={(v) => void app().updateSetup({ mirrored: v === 'yes' })}
            aria-label="Mirrored"
            className="justify-self-start"
          />
          <span className="col-start-2 -mt-1 text-small text-fg-muted">{MIRRORED_HINT}</span>
        </>
      }
      deletion={{
        label: armed ? deleteText(s.scans) : 'Delete setup…',
        armed,
        run: () => void app().deleteSetup(),
      }}
    >
      <div
        data-component="FlatFieldCheck"
        className="flex flex-col gap-2 rounded-control border border-line-card px-3.5 py-3"
      >
        <div className="flex items-center gap-2.5">
          <span className="font-mono text-label font-semibold tracking-[.14em] text-fg-muted">FLAT-FIELD</span>
          <span className="truncate font-mono text-[12.5px]">{s.flatField ? fileName(s.flatField) : 'none'}</span>
          <FlatBadge status={status} />
        </div>
        {problems.map((p) => (
          <span key={p} className="text-small leading-normal">
            {p}
          </span>
        ))}
        {candidate && (
          <div className="flex flex-col gap-1.5 rounded-control border border-line bg-frame-panel px-3 py-2.5">
            <div className="flex items-center gap-2.5">
              <span className="font-mono text-[9.5px] font-semibold tracking-[.1em] text-fg-muted">
                NEW FILE · CHECKED
              </span>
              <span className="truncate font-mono text-small">{fileName(candidate.flat)}</span>
              <FlatBadge status={'error' in candidate ? 'MISSING' : warnedStatus(candidate.warnings)} />
            </div>
            {('error' in candidate
              ? [candidate.error]
              : candidateLines(candidate.warnings, candidate.peak, candidate.camera)
            ).map((l) => (
              <span key={l} className="text-small leading-normal text-fg-soft">
                {l}
              </span>
            ))}
            <div className="flex gap-1.5 pt-0.5">
              {'error' in candidate || candidate.warnings.length ? (
                <>
                  <Button size="sm" onClick={() => void app().replaceFlat()}>
                    Choose another…
                  </Button>
                  {!('error' in candidate) && (
                    <Button size="sm" variant="quiet" onClick={() => void app().useCandidate()}>
                      Use anyway
                    </Button>
                  )}
                </>
              ) : (
                <Button size="sm" className="border-line-emphasis" onClick={() => void app().useCandidate()}>
                  Use this flat
                </Button>
              )}
            </div>
          </div>
        )}
        <div>
          <Button size="sm" onClick={() => void app().replaceFlat()}>
            Replace flat…
          </Button>
        </div>
      </div>
      <div className="flex flex-col gap-1.5 text-[12.5px] leading-[1.55] text-fg-secondary">
        <span className="font-mono text-small text-fg-soft">{usageText(s)}</span>
        <span>
          Each scan keeps its own copy of the setup it was made with. Editing or deleting this setup never changes an
          existing scan — use Change setup… on a scan to render it again.
        </span>
      </div>
    </LibraryDetail>
  );
}

export function SetupLibrary() {
  const lib = useApp((st) => st.setupLib);
  const setups = useData((d) => d.setups);
  const flats = useData((d) => d.flats);
  const selected = setups.find((s) => s.id === lib?.selected) ?? setups[0];
  const pickFor = lib?.pickFor ?? null;
  const title =
    pickFor === 'import' ? 'Choose a scan setup' : pickFor ? `Change setup · ${pickFor.name}` : 'Scan setups';
  const pickLabel = pickFor === 'import' ? 'Use for this import' : pickFor ? `Use for ${pickFor.name}` : '';
  return (
    <LibraryDialog
      overlay="setups"
      when={!!lib}
      title={title}
      sub="Light, lens and flat-field you scan with"
      action={
        <Button size="md" className="text-small" onClick={() => void app().newSetup()}>
          New setup <ButtonKey>{keyLabel('setups.new')}</ButtonKey>
        </Button>
      }
      component="SetupLibrary"
      screenLabel="Scan-setup library"
      listId={IDS.setupList}
      listLabel="Scan setups"
      activeId={selected && `setup-${selected.id}`}
      rows={setups.map((s, i) => (
        <SetupRow key={s.id} s={s} first={i === 0} selected={s.id === selected?.id} flats={flats} />
      ))}
      detail={selected && <SetupDetail key={selected.id} s={selected} flats={flats} />}
      hints={hints(!!pickFor)}
      actions={
        pickFor &&
        selected && (
          <Button variant="primary" size="lg" onClick={() => app().pickSetup(selected.id)}>
            {pickLabel} <ButtonKey>{keyLabel('setups.enter', ['dialog.setups'])}</ButtonKey>
          </Button>
        )
      }
      size="lg"
    />
  );
}
