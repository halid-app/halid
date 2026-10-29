import { useEffect, type ReactNode } from 'react';
import type { RollEntry, RollPatch } from '../../backend/contract.gen';
import { showDay } from '../../domain/dates';
import { formatOptions } from '../../domain/formats';
import { useDraft } from '../../hooks/useDraft';
import { useConversionRows } from '../../controls/live';
import { useApp } from '../../store/app';
import { isSingleDay } from '../../store/roll';
import { useData } from '../../store/data';
import { IDS } from '../../store/dom';
import { Button, Segmented, SectionLabel, TextArea, TextField } from '../atoms';
import { DateRangeField, StockPicker, SuggestField } from '../molecules';
import { cameras, lenses } from '../../domain/suggest';
import { useShallow } from 'zustand/react/shallow';
import { DetailControls } from './DetailControls';

const RANGE_OPTIONS = [
  { value: 'single', label: 'Single day' },
  { value: 'range', label: 'Range' },
] as const;

export const FormLabel = ({ children, top = false }: { children: ReactNode; top?: boolean }) => (
  <label className={top ? 'self-start pt-2 text-[12.5px] text-fg-tertiary' : 'text-[12.5px] text-fg-tertiary'}>
    {children}
  </label>
);

/** The label/field grid shared by the roll page and import. */
export const FormGrid = ({ children }: { children: ReactNode }) => (
  <div className="grid grid-cols-[96px_minmax(0,1fr)] items-center gap-x-4 gap-y-3.5">{children}</div>
);

const { setRoll, setFormat, setFormFocus, openOverlay, setShotMode, setDates, loadRollVariant } = useApp.getState();

/**
 * The selected variant's conversion settings (FR-LIB-13): its process, the
 * B&W source and where its auto levels come from, read again whenever the
 * selection changes.
 */
function RollConversion() {
  const sel = useApp((s) => s.rowSel);
  const offline = useData((d) => !!sel && !!d.offline[sel.scan]);
  const rows = useConversionRows();
  // Again once an offline scan is back.
  useEffect(() => void loadRollVariant(), [sel?.scan, sel?.variant, offline]);
  if (!rows.length) return null;
  return (
    <div data-component="RollConversion" className="flex flex-col border-t border-line-subtle pt-2.5">
      <DetailControls rows={rows} className="pt-[3px] pr-1 pb-1 pl-[3px]" />
    </div>
  );
}

/** Roll metadata (FR-LIB-03…06): edits apply immediately, there is no save. */
export function RollMetadataForm({ roll }: { roll: RollEntry }) {
  const sameDay = useData((d) =>
    roll.shot.start ? d.order.filter((id) => d.rolls[id]?.shot.start === roll.shot.start).length : 1,
  );
  const single = useApp((s) => isSingleDay(s, roll));
  const set = (patch: RollPatch) => setRoll(roll.id, patch);
  // While typing, an empty name is just a cleared field: the backend keeps the old one.
  const name = useDraft(roll.name, (v) => setRoll(roll.id, { name: v }, { emptyName: null }));
  const seq = useDraft(String(roll.seq ?? 1), (v) => set({ seq: Number(v.replace(/\D/g, '')) || null }));
  // What the other rolls were shot with (FR-LIB-06).
  const others = useData(useShallow((d) => Object.values(d.rolls).filter((r) => r.id !== roll.id)));
  const camera = useDraft(roll.camera, (camera) => set({ camera }));
  const lens = useDraft(roll.lens, (lens) => set({ lens }));
  const notes = useDraft(roll.notes, (notes) => set({ notes }));
  return (
    <div
      data-component="RollMetadataForm"
      onFocus={() => setFormFocus(true)}
      onBlur={(e) => {
        const form = e.currentTarget;
        setTimeout(() => {
          if (!form.contains(document.activeElement)) setFormFocus(false);
        }, 0);
      }}
      className="flex flex-col gap-4"
    >
      <SectionLabel>ROLL</SectionLabel>
      <FormGrid>
        <FormLabel>Name</FormLabel>
        <TextField id={IDS.rollName} {...name.field} placeholder="e.g. Harbour" className="font-medium" />
        <FormLabel>Film stock</FormLabel>
        <StockPicker target="roll" stock={roll.stock} />
        <FormLabel>Format</FormLabel>
        <Segmented
          size="lg"
          options={formatOptions()}
          value={typeof roll.format === 'string' ? roll.format : ''}
          onChange={(f) => f && setFormat(f)}
          className="max-w-full flex-wrap justify-self-start"
          aria-label="Format"
        />
        <FormLabel>Shot</FormLabel>
        <DateRangeField
          target="roll"
          from={showDay(roll.shot.start)}
          to={single ? '' : showDay(roll.shot.end)}
          single={single}
          onFrom={(v) => useApp.getState().dpSet('roll', 'from', v)}
          onTo={(v) => useApp.getState().dpSet('roll', 'to', v)}
        >
          <Segmented
            size="lg"
            options={RANGE_OPTIONS}
            value={single ? 'single' : 'range'}
            onChange={setShotMode}
            aria-label="Shot on"
          />
          <button
            type="button"
            onClick={() => setDates('roll', '', '')}
            className="px-1.5 py-px text-small text-fg-tertiary hover:text-fg"
          >
            Clear
          </button>
        </DateRangeField>
        <FormLabel>Roll on day</FormLabel>
        <div className="flex items-center gap-2.5">
          <TextField mono {...seq.field} className="w-12 text-center" aria-label="Roll on day" />
          <span className="text-small text-fg-muted">
            {sameDay > 1
              ? `of ${sameDay} rolls shot ${showDay(roll.shot.start)} · sets their order`
              : 'Only roll shot on this day'}
          </span>
        </div>
        <FormLabel>Camera</FormLabel>
        <SuggestField
          field="roll.camera"
          value={camera.field.value}
          onText={camera.setText}
          onBlur={camera.field.onBlur}
          options={cameras(others)}
          aria-label="Camera"
        />
        <FormLabel>Lens</FormLabel>
        <SuggestField
          field="roll.lens"
          value={lens.field.value}
          onText={lens.setText}
          onBlur={lens.field.onBlur}
          options={lenses(others, camera.field.value)}
          aria-label="Lens"
        />
        <FormLabel top>Notes</FormLabel>
        <TextArea rows={3} {...notes.field} />
      </FormGrid>
      <RollConversion />
      <div className="flex items-center gap-3 pt-1.5">
        <Button variant="quiet" size="md" className="text-small" onClick={() => openOverlay('remove')}>
          Remove from library…
        </Button>
        <span className="text-small text-fg-muted">Files on disk are never deleted.</span>
      </div>
    </div>
  );
}
