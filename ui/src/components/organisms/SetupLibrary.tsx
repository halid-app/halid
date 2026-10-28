// The scan-setup library (FR-LENS-02, -03; the handoff's `SetupLibrary`):
// the setups, the last used first, and the selected one's fields and
// flat-field. Opened to look, or to pick a setup for an import or a scan.
import { useState } from 'react';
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
import { keyLabel } from '../../keys/describe';
import { show, type HintSpec } from '../../keys/hints';
import { overlayScopes } from '../../keys/scopes';
import { cn } from '../../lib/cn';
import { useApp } from '../../store/app';
import { useData } from '../../store/data';
import { IDS } from '../../store/dom';
import { Button, ButtonKey, Segmented, SelectionMarker, TextField } from '../atoms';
import { HintText } from '../molecules';
import { closeDialog, DialogShell } from './Dialog';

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
    <div
      id={`setup-${s.id}`}
      role="option"
      aria-selected={selected}
      tabIndex={-1}
      data-component="SetupRow"
      onClick={() => app().selectSetup(s.id)}
      onDoubleClick={() => pick && app().pickSetup(s.id)}
      className={cn(
        'grid cursor-pointer grid-cols-[12px_minmax(0,1fr)_auto] gap-x-2.5 gap-y-1 py-2.5 pr-[18px] pl-2.5 hover:bg-row-hover',
        selected && 'bg-press hover:bg-press',
      )}
    >
      <SelectionMarker on={selected} className="row-span-3 text-[11px]" />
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
    </div>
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
  id,
  mono,
}: {
  label: string;
  value: string;
  parse?: (text: string) => boolean;
  commit: (text: string) => void;
  id?: string;
  mono?: boolean;
}) {
  const [draft, setDraft] = useState<string | null>(null);
  return (
    <>
      <label htmlFor={id ?? label} className="text-[12.5px] text-fg-tertiary">
        {label}
      </label>
      <TextField
        id={id ?? label}
        mono={mono}
        value={draft ?? value}
        onChange={(e) => {
          setDraft(e.target.value);
          if (!parse || parse(e.target.value)) commit(e.target.value);
        }}
        onBlur={() => setDraft(null)}
        className={cn('h-[30px]', mono ? 'w-[110px]' : 'text-[13px]')}
      />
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
    <div className="flex flex-col gap-3.5 overflow-auto px-[22px] py-[18px]" key={s.id}>
      <div className="grid grid-cols-[110px_minmax(0,1fr)] items-center gap-x-3.5 gap-y-2.5">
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
      </div>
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
      <div className="mt-auto flex gap-2">
        <Button variant={armed ? 'confirm' : 'quiet'} size="md" onClick={() => void app().deleteSetup()}>
          {armed ? deleteText(s.scans) : 'Delete setup…'}
        </Button>
      </div>
    </div>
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
    <DialogShell
      overlay="setups"
      when={!!lib}
      title={title}
      focusId={IDS.setupList}
      component="SetupLibrary"
      screenLabel="Scan-setup library"
      className="flex h-[620px] w-[1000px] max-w-full flex-col overflow-hidden rounded-dialog border border-line bg-panel"
    >
      <div className="flex h-[52px] flex-none items-center gap-3.5 border-b border-line-subtle px-[22px]">
        <span className="text-[16px] font-semibold">{title}</span>
        <span className="text-small text-fg-muted">Light, lens and flat-field you scan with</span>
        <div className="flex-1" />
        <Button size="md" className="text-small" onClick={() => void app().newSetup()}>
          New setup <ButtonKey>{keyLabel('setups.new')}</ButtonKey>
        </Button>
      </div>
      <div className="grid min-h-0 flex-1 grid-cols-[minmax(0,1fr)_minmax(0,1.1fr)]">
        <div
          id={IDS.setupList}
          role="listbox"
          aria-label="Scan setups"
          aria-activedescendant={selected ? `setup-${selected.id}` : undefined}
          tabIndex={0}
          className="overflow-auto border-r border-line-subtle py-2 outline-none"
        >
          {setups.map((s, i) => (
            <SetupRow key={s.id} s={s} first={i === 0} selected={s.id === selected?.id} flats={flats} />
          ))}
        </div>
        {selected ? <SetupDetail s={selected} flats={flats} /> : <div />}
      </div>
      <div className="flex h-[52px] flex-none items-center gap-2 border-t border-line-subtle px-[22px]">
        <HintText hints={hints(!!pickFor)} scopes={overlayScopes('setups')} className="text-fg-faint" />
        <div className="flex-1" />
        <Button variant="ghost" size="lg" onClick={closeDialog}>
          Close <ButtonKey>{keyLabel('dialog.close')}</ButtonKey>
        </Button>
        {pickFor && selected && (
          <Button variant="primary" size="lg" onClick={() => app().pickSetup(selected.id)}>
            {pickLabel} <ButtonKey>{keyLabel('setups.enter', ['dialog.setups'])}</ButtonKey>
          </Button>
        )}
      </div>
    </DialogShell>
  );
}
