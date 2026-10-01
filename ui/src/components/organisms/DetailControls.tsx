import type { FilmType, LabCorrection, RollEntry } from '../../backend/contract.gen';
import { readout, signed } from '../../domain/steps';
import { PROCESS_LABELS } from '../../domain/stocks';
import type { DetailTab } from '../../domain/types';
import { keyLabel, keysText } from '../../keys/describe';
import { cn } from '../../lib/cn';
import { useApp } from '../../store/app';
import { Button, Segmented } from '../atoms';

type Control =
  | { id: string; type: 'seg'; label: string; opts: string[]; def: string }
  | { id: string; type: 'slider'; label: string; min: number; max: number; def: number }
  | { id: string; type: 'note'; label: string; text: string }
  | { id: string; type: 'btn'; label: string; text: string; primary?: boolean };

/** The Edit tabs other than Lab (keys 2–9), as prototyped. Their settings are M2's. */
export function controlDefs(tab: DetailTab, roll: RollEntry, film: FilmType, steps: LabCorrection): Control[] {
  switch (tab) {
    case 'Film':
      return [
        { id: 'film', type: 'seg', label: 'Film type', opts: ['C-41', 'B&W', 'E-6'], def: PROCESS_LABELS[film] },
        { id: 'levels', type: 'seg', label: 'Levels', opts: ['Roll', 'Frame'], def: 'Roll' },
        {
          id: 'stk',
          type: 'note',
          label: 'Stock',
          text: roll.stock ? `${roll.stock.name}${roll.stock.iso ? ` · ISO ${roll.stock.iso}` : ''}` : '—',
        },
      ];
    case 'Base':
      return [
        { id: 'base', type: 'seg', label: 'Film base', opts: ['Auto', 'Sampled', 'Manual'], def: 'Auto' },
        { id: 'bn', type: 'note', label: 'Base density  R · G · B', text: '0.214 · 0.482 · 0.713' },
        { id: 'smp', type: 'btn', label: 'Region', text: 'Sample region…' },
      ];
    case 'Levels':
      return [
        { id: 'bp', type: 'slider', label: 'Black point', min: -20, max: 20, def: 0 },
        { id: 'wp', type: 'slider', label: 'White point', min: -20, max: 20, def: 0 },
        {
          id: 'clip',
          type: 'seg',
          label: `Clipping warnings  ${keyLabel('edit.toggleClipping')}`,
          opts: ['Off', 'On'],
          def: 'Off',
        },
      ];
    case 'Tone':
      return [
        { id: 'look', type: 'seg', label: 'Look', opts: ['Neutral', 'Soft', 'Punchy'], def: 'Neutral' },
        { id: 'exp', type: 'slider', label: 'Exposure', min: -20, max: 20, def: 0 },
        { id: 'con', type: 'slider', label: 'Contrast', min: -50, max: 50, def: 0 },
        { id: 'shd', type: 'slider', label: 'Shadows', min: -50, max: 50, def: 0 },
        { id: 'hil', type: 'slider', label: 'Highlights', min: -50, max: 50, def: 0 },
      ];
    case 'Color':
      return [
        {
          id: 'labn',
          type: 'note',
          label: 'Lab steps',
          text: readout(film, steps)
            .map((p) => p.label + p.value)
            .join(' '),
        },
        { id: 'sat', type: 'slider', label: 'Saturation', min: -50, max: 50, def: 0 },
        { id: 'vib', type: 'slider', label: 'Vibrance', min: -50, max: 50, def: 0 },
      ];
    case 'Lens':
      return [
        { id: 'dist', type: 'seg', label: 'Distortion', opts: ['Off', 'Profile'], def: 'Profile' },
        { id: 'vig', type: 'slider', label: 'Vignetting', min: 0, max: 100, def: 50 },
        { id: 'ca', type: 'seg', label: 'Chromatic aberration', opts: ['Off', 'Auto'], def: 'Auto' },
      ];
    case 'Crop':
      return [
        { id: 'asp', type: 'seg', label: 'Aspect', opts: ['Original', '3:2', '1:1', '4:5'], def: 'Original' },
        {
          id: 'rot',
          type: 'seg',
          label: `Rotate  ${keysText(['edit.rotateLeft', 'edit.rotateRight'])}`,
          opts: ['0°', '90°', '180°', '270°'],
          def: '0°',
        },
        { id: 'flip', type: 'seg', label: `Flip  ${keyLabel('edit.flip')}`, opts: ['Off', 'Horizontal'], def: 'Off' },
      ];
    case 'Export':
      return [
        { id: 'fmt', type: 'seg', label: 'Format', opts: ['TIFF 16-bit', 'JPEG'], def: 'TIFF 16-bit' },
        { id: 'spc', type: 'seg', label: 'Color space', opts: ['sRGB', 'Adobe RGB', 'ProPhoto'], def: 'Adobe RGB' },
        { id: 'sz', type: 'seg', label: 'Size', opts: ['Full', 'Proxy'], def: 'Full' },
        { id: 'go', type: 'btn', label: '', text: 'Export…', primary: true },
      ];
    default:
      return [];
  }
}

const num = (ctl: Record<string, string | number>, id: string, d = 0) => Number(ctl[id] ?? d);

/** The faked effect of the Tone/Levels/Color controls on the photo, as a CSS filter ("" when untouched). */
export function extraFilter(ctl: Record<string, string | number>): string {
  const lk = ctl.look ?? 'Neutral';
  const b = 1 + num(ctl, 'exp') * 0.02 + num(ctl, 'shd') * 0.001;
  const c =
    (1 + num(ctl, 'con') / 200 + (num(ctl, 'wp') - num(ctl, 'bp')) * -0.004) *
    (lk === 'Soft' ? 0.9 : lk === 'Punchy' ? 1.12 : 1);
  const s = 1 + num(ctl, 'sat') / 100 + num(ctl, 'vib') / 200 + (lk === 'Punchy' ? 0.1 : 0);
  if (b === 1 && c === 1 && s === 1) return '';
  return `brightness(${b.toFixed(3)}) contrast(${c.toFixed(3)}) saturate(${s.toFixed(2)})`;
}

export function frameTransform(ctl: Record<string, string | number>) {
  const rot = { '0°': 0, '90°': 90, '180°': 180, '270°': 270 }[String(ctl.rot ?? '0°')] ?? 0;
  return `rotate(${rot}deg) scaleX(${ctl.flip === 'Horizontal' ? -1 : 1})`;
}

interface DetailControlsProps {
  tab: DetailTab;
  roll: RollEntry;
  film: FilmType;
  steps: LabCorrection;
}

export function DetailControls({ tab, roll, film, steps }: DetailControlsProps) {
  const ctl = useApp((s) => s.ctl);
  const { setCtl, toast, openExport } = useApp.getState();
  return (
    <div
      data-component="DetailControls"
      className="flex min-h-0 flex-1 flex-wrap content-start gap-x-7 gap-y-3.5 overflow-auto"
    >
      {controlDefs(tab, roll, film, steps).map((c) => {
        const val = 'def' in c ? (ctl[c.id] ?? c.def) : undefined;
        const changed = 'def' in c && val !== c.def;
        return (
          <div key={c.id} className="flex min-w-[190px] flex-col gap-[7px]">
            <div className="flex justify-between gap-3 text-small text-fg-tertiary">
              <span>{c.label}</span>
              <span className={cn('font-mono', changed ? 'text-accent' : 'text-fg-tertiary')}>
                {c.type === 'slider' ? signed(Number(val)) : ''}
              </span>
            </div>
            {c.type === 'slider' && (
              <input
                type="range"
                min={c.min}
                max={c.max}
                value={Number(val)}
                onChange={(e) => setCtl(c.id, Number(e.target.value))}
                onDoubleClick={() => setCtl(c.id, c.def)}
                aria-label={c.label}
                className="m-0.5 w-[190px]"
              />
            )}
            {c.type === 'seg' && (
              <Segmented
                options={c.opts.map((o) => ({ value: o, label: o }))}
                value={String(val)}
                onChange={(o) => (o === 'E-6' ? toast('E-6 is not supported yet') : setCtl(c.id, o))}
                className="w-max"
                optionClassName="px-[9px]"
                aria-label={c.label}
              />
            )}
            {c.type === 'note' && <span className="font-mono text-[12.5px] text-fg">{c.text}</span>}
            {c.type === 'btn' && (
              <Button
                variant={c.primary ? 'primary' : 'outline'}
                size="sm"
                className="w-max"
                onClick={() => (c.primary ? openExport() : toast('Drag a rectangle on the film base'))}
              >
                {c.text}
              </Button>
            )}
          </div>
        );
      })}
    </div>
  );
}
