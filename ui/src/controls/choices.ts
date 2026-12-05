// Choices that aren't settings, as controls (FR-KEY-10): one Tab stop, ↑ ↓ through the options. Their component draws one, the keys read it (live.ts).
import type { Process } from '../backend/contract.gen';
import { MIRRORED_OPTIONS } from '../domain/setups';
import { PROCESS_LABELS } from '../domain/stocks';
import { viewChoice, type ControlModel } from './model';

interface Option<T extends string> {
  value: T;
  label: string;
}

/** There's no default to go back to: ⌫ does nothing. */
function choice<T extends string>(
  id: string,
  label: string,
  options: readonly Option<T>[],
  value: T,
  set: (value: T) => void,
): ControlModel {
  const model = viewChoice(id, { label }, [...options], value, (to) => {
    const next = options.find((o) => o.value === to);
    if (next && to !== value) set(next.value);
  });
  return {
    ...model,
    change: (op) => {
      if (op.type !== 'reset') model.change(op);
    },
  };
}

/** Its options and value as `Segmented` takes them, and the control it is. */
export const segmented = (c: ControlModel) => ({
  control: { id: c.id },
  'aria-label': c.label,
  options: c.options.map((o) => ({ value: String(o.value), label: o.label })),
  value: String(c.value),
  onChange: (value: string) => c.change({ type: 'set', value }),
});

const SHOT: readonly Option<'single' | 'range'>[] = [
  { value: 'single', label: 'Single day' },
  { value: 'range', label: 'Range' },
];

export const shotChoice = (single: boolean, set: (mode: 'single' | 'range') => void) =>
  choice('rollShot', 'Shot on', SHOT, single ? 'single' : 'range', set);

const PROCESSES = (Object.keys(PROCESS_LABELS) as Process[]).map((value) => ({ value, label: PROCESS_LABELS[value] }));

export const processChoice = (process: Process, set: (process: Process) => void) =>
  choice('customStockProcess', 'Process', PROCESSES, process, set);

export const mirroredChoice = (mirrored: boolean, set: (mirrored: boolean) => void) =>
  choice('setupMirrored', 'Mirrored', MIRRORED_OPTIONS, mirrored ? 'yes' : 'no', (v) => set(v === 'yes'));
