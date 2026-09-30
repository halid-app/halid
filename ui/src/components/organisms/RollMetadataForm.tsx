import type { ReactNode } from 'react';
import { FORMAT_KEYS, FORMATS } from '../../domain/formats';
import type { Roll } from '../../domain/types';
import { useApp } from '../../store/app';
import { IDS } from '../../store/dom';
import { Button, Segmented, SectionLabel, TextArea, TextField } from '../atoms';
import { DateRangeField, StockPicker } from '../molecules';

const FORMAT_OPTIONS = FORMAT_KEYS.map((k) => ({ value: k, label: FORMATS[k].short }));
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

/** Roll metadata (FR-LIB-03…06): edits apply immediately, there is no save. */
export function RollMetadataForm({ roll }: { roll: Roll }) {
  const rolls = useApp((s) => s.rolls);
  const { setRoll, setFormat, setFormFocus, setOverlay } = useApp.getState();
  const set = (patch: Partial<Roll>) => setRoll(roll.id, patch);
  const sameDay = roll.from ? rolls.filter((x) => x.from === roll.from).length : 1;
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
        <TextField
          id={IDS.rollName}
          value={roll.name}
          onChange={(e) => set({ name: e.target.value })}
          placeholder="e.g. Harbour"
          className="font-medium"
        />
        <FormLabel>Film stock</FormLabel>
        <StockPicker target="roll" stock={roll.stock} process={roll.process} iso={roll.iso} />
        <FormLabel>Format</FormLabel>
        <Segmented
          size="lg"
          options={FORMAT_OPTIONS}
          value={roll.format}
          onChange={setFormat}
          className="max-w-full flex-wrap justify-self-start"
          aria-label="Format"
        />
        <FormLabel>Shot</FormLabel>
        <DateRangeField
          target="roll"
          from={roll.from}
          to={roll.single ? '' : roll.to}
          single={roll.single}
          onFrom={(from) => set({ from })}
          onTo={(to) => set({ to })}
        >
          <Segmented
            size="lg"
            options={RANGE_OPTIONS}
            value={roll.single ? 'single' : 'range'}
            onChange={(v) => set({ single: v === 'single' })}
            aria-label="Shot on"
          />
          <button
            type="button"
            onClick={() => set({ from: '', to: '' })}
            className="px-1.5 py-px text-small text-fg-tertiary hover:text-fg"
          >
            Clear
          </button>
        </DateRangeField>
        <FormLabel>Roll on day</FormLabel>
        <div className="flex items-center gap-2.5">
          <TextField
            mono
            value={String(roll.seq ?? 1)}
            onChange={(e) => set({ seq: Number(e.target.value.replace(/\D/g, '')) || undefined })}
            className="w-12 text-center"
            aria-label="Roll on day"
          />
          <span className="text-small text-fg-muted">
            {sameDay > 1 ? `of ${sameDay} rolls shot ${roll.from} · sets their order` : 'Only roll shot on this day'}
          </span>
        </div>
        <FormLabel>Camera</FormLabel>
        <TextField value={roll.camera} onChange={(e) => set({ camera: e.target.value })} />
        <FormLabel>Lens</FormLabel>
        <TextField value={roll.lens} onChange={(e) => set({ lens: e.target.value })} />
        <FormLabel top>Notes</FormLabel>
        <TextArea rows={3} value={roll.notes} onChange={(e) => set({ notes: e.target.value })} />
      </FormGrid>
      <div className="flex items-center gap-3 pt-1.5">
        <Button variant="quiet" size="md" className="text-small" onClick={() => setOverlay('remove')}>
          Remove from library…
        </Button>
        <span className="text-small text-fg-muted">Files on disk are never deleted.</span>
      </div>
    </div>
  );
}
