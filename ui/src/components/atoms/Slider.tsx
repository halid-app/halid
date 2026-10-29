import { useRef, type MouseEvent } from 'react';
import { cn } from '../../lib/cn';

interface SliderProps {
  /** The control it changes: `data-ctl`, for the keys (commands/controls.ts). */
  id: string;
  label: string;
  min: number;
  max: number;
  step: number;
  value: number;
  /** Marked with a tick; the fill runs from it to the value. */
  defaultValue: number;
  disabled?: boolean;
  /** A value from the pointer; `drag` for each step of a drag after its first. */
  onSet: (value: number, drag: boolean) => void;
  onReset: () => void;
  /** Its tooltip: what the pointer and its keys do. */
  title?: string;
}

const at = (v: number, min: number, max: number) => `${((Math.max(min, Math.min(max, v)) - min) / (max - min)) * 100}%`;

/**
 * A control's slider (the handoff's `Slider`): a 2px track, the default
 * ticked, a fill from the default to the value and a 5×14 thumb. Click or
 * drag to set it, double-click to reset it; the keys come from the key map.
 */
export function Slider({
  id,
  label,
  min,
  max,
  step,
  value,
  defaultValue,
  disabled,
  onSet,
  onReset,
  title,
}: SliderProps) {
  const track = useRef<HTMLDivElement>(null);
  const from = Math.min(value, defaultValue);
  const to = Math.max(value, defaultValue);

  const down = (e: MouseEvent<HTMLDivElement>) => {
    if (e.button !== 0 || disabled) return;
    e.preventDefault();
    e.currentTarget.focus();
    // Only values that differ are sent: the first one starts the change the
    // rest of the drag amends.
    let last = value;
    let sent = false;
    const set = (clientX: number) => {
      const box = track.current?.getBoundingClientRect();
      if (!box?.width) return;
      const t = Math.max(0, Math.min(1, (clientX - box.left) / box.width));
      const v = Math.round((min + t * (max - min)) / step) * step;
      if (Math.abs(v - last) < step / 2) return;
      onSet(v, sent);
      last = v;
      sent = true;
    };
    set(e.clientX);
    const move = (ev: globalThis.MouseEvent) => set(ev.clientX);
    const up = () => {
      window.removeEventListener('mousemove', move);
      window.removeEventListener('mouseup', up);
    };
    window.addEventListener('mousemove', move);
    window.addEventListener('mouseup', up);
  };

  return (
    <div
      ref={track}
      data-component="Slider"
      data-ctl={id}
      data-key-scope="controls"
      tabIndex={disabled ? -1 : 0}
      role="slider"
      aria-label={label}
      aria-valuemin={min}
      aria-valuemax={max}
      aria-valuenow={value}
      aria-disabled={disabled}
      title={title}
      onMouseDown={down}
      onDoubleClick={() => !disabled && onReset()}
      className={cn(
        'relative h-[22px] min-w-0 rounded-badge focus:outline focus:outline-offset-2 focus:outline-accent',
        disabled ? 'cursor-default' : 'cursor-pointer',
      )}
    >
      <div className="absolute inset-x-0 top-2.5 h-slider-track bg-selected" />
      <div
        className="absolute top-2.5 h-slider-track bg-line-emphasis"
        style={{ left: at(from, min, max), width: `calc(${at(to, min, max)} - ${at(from, min, max)})` }}
      />
      <div
        title="Default"
        className="absolute top-1 h-3.5 w-px bg-fg-tertiary"
        style={{ left: at(defaultValue, min, max) }}
      />
      <div
        className="absolute top-1 -ml-0.5 h-slider-thumb-h w-slider-thumb-w rounded-[1px] bg-highlight"
        style={{ left: at(value, min, max) }}
      />
    </div>
  );
}
