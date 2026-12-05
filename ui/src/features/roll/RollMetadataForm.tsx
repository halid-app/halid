import { runCommand } from '../../commands';
import type { RollEntry, RollPatch } from '../../backend/contract.gen';
import { showDay } from '../../domain/dates';
import { formatOptions } from '../../domain/formats';
import { useDraft } from '../../hooks/useDraft';
import { useApp } from '../../store/app';
import { isSingleDay } from '../../store/roll';
import { useData } from '../../store/data';
import { IDS } from '../../store/dom';
import { Button, GroupHeading, Segmented, TextArea, TextField, FormGrid, FormLabel } from '../../ui';
import { DateRangeField } from './DateRangeField';
import { StockPicker } from './StockPicker';
import { SuggestField } from './SuggestField';

const RANGE_OPTIONS = [
  { value: 'single', label: 'Single day' },
  { value: 'range', label: 'Range' },
] as const;

const { setRoll, setFormat, setShotMode, setDates } = useApp.getState();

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
  const camera = useDraft(roll.camera, (camera) => set({ camera }));
  const lens = useDraft(roll.lens, (lens) => set({ lens }));
  const notes = useDraft(roll.notes, (notes) => set({ notes }));
  return (
    <div data-component="RollMetadataForm" className="flex flex-col gap-2">
      <GroupHeading text="ROLL" />
      <FormGrid dense>
        <FormLabel>Name</FormLabel>
        <TextField id={IDS.rollName} {...name.field} placeholder="e.g. Harbour" className="font-medium" />
        <FormLabel>Film stock</FormLabel>
        <StockPicker target="roll" stock={roll.stock} />
        <FormLabel>Format</FormLabel>
        <Segmented
          size="sm"
          options={formatOptions()}
          value={typeof roll.format === 'string' ? roll.format : ''}
          onChange={(f) => f && f !== roll.format && setFormat(f)}
          control={{ id: 'rollFormat' }}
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
            size="sm"
            options={RANGE_OPTIONS}
            value={single ? 'single' : 'range'}
            onChange={setShotMode}
            aria-label="Shot on"
          />
          <Button variant="text" size="inline" onClick={() => setDates('roll', '', '')}>
            Clear
          </Button>
        </DateRangeField>
        <FormLabel>Roll on day</FormLabel>
        <div className="flex items-center gap-2.5">
          <TextField mono {...seq.field} className="w-12 text-center" aria-label="Roll on day" />
          <span className="text-small text-fg-tertiary">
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
          names={{ type: 'camera' }}
          roll={roll.id}
          aria-label="Camera"
        />
        <FormLabel>Lens</FormLabel>
        <SuggestField
          field="roll.lens"
          value={lens.field.value}
          onText={lens.setText}
          onBlur={lens.field.onBlur}
          names={{ type: 'lens', camera: camera.field.value }}
          roll={roll.id}
          aria-label="Lens"
        />
        <FormLabel top>Notes</FormLabel>
        <TextArea rows={3} {...notes.field} />
      </FormGrid>
      <div className="flex items-center gap-3 pt-1.5">
        <Button
          variant="quiet"
          size="28"
          className="text-small"
          onClick={() => runCommand('roll.remove', { id: roll.id })}
        >
          Remove from library…
        </Button>
        <span className="text-small text-fg-tertiary">Files on disk are never deleted.</span>
      </div>
    </div>
  );
}
