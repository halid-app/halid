import { runRef, type CommandId } from '../../commands';
import { SURFACES } from '../../domain/controls';
import { cropReadout } from '../../domain/crop';
import { baseText } from '../../domain/density';
import { handleAt, handleName, sideOf } from '../../domain/corners';
import { checkCrop } from '../../domain/states';
import { colourText } from '../../domain/steps';
import { keyLabel, keysText } from '../../keys/describe';
import { useApp } from '../../store/app';
import { useActive, useFrame } from '../../store/hooks';
import type { EditMode } from '../../store/mode';
import { Badge, Button, ButtonKey } from '../../ui';

interface BarButton {
  label: string;
  command: CommandId;
  /** Its keys, when they aren't just the command's first. */
  keys?: string;
  primary?: boolean;
  disabled?: boolean;
}

/** What the bar says and offers, by mode. */
function bar(mode: EditMode, frame: ReturnType<typeof useFrame>) {
  const apply = (label: string, disabled = false): BarButton => ({
    label,
    command: 'mode.apply',
    primary: true,
    disabled,
  });
  const cancel: BarButton = { label: 'Cancel', command: 'mode.cancel' };
  const view: BarButton = {
    label: 'negative' in mode && mode.negative ? 'Show converted' : 'Show negative',
    command: 'mode.negative',
  };
  switch (mode.kind) {
    case 'base': {
      const p = mode.probe?.kind === 'base' ? mode.probe : null;
      return {
        title: 'FILM BASE',
        tag: 'ALL FRAMES',
        info: p
          ? p.base
            ? `${SURFACES[p.on].toUpperCase()} · ${baseText(p.base)}`
            : SURFACES[p.on].toUpperCase()
          : '—',
        buttons: [
          view,
          {
            label: `Zoom ${mode.zoom}×`,
            command: 'mode.zoomIn',
            keys: keysText(['mode.zoomIn', 'mode.zoomOut']),
          } satisfies BarButton,
          cancel,
          apply('Use as film base', p?.on !== 'rebate'),
        ],
      };
    }
    case 'neutral': {
      const p = mode.probe?.kind === 'neutral' ? mode.probe : null;
      return { title: 'NEUTRAL', info: p ? `Patch → ${colourText(p.steps)}` : '—', buttons: [cancel, apply('Apply')] };
    }
    case 'crop': {
      const size = frame?.layout?.frameSize;
      return {
        title: 'CROP',
        info: size ? cropReadout(mode.draft, size, Number(frame?.controls.straighten ?? 0)) : '',
        buttons: [
          { label: 'Reset to detected', command: 'mode.reset' } satisfies BarButton,
          cancel,
          apply('Apply crop'),
        ],
      };
    }
    case 'corners': {
      // Where the handle is, in the capture's pixels: a side says only how far across or down it is.
      const [w, h] = frame?.layout?.captureSize ?? [1, 1];
      const [x, y] = handleAt(mode.draft, mode.selected);
      const k = sideOf(mode.selected);
      const at = [
        k === null || k % 2 === 1 ? `x ${Math.round(x * w)}` : '',
        k === null || k % 2 === 0 ? `y ${Math.round(y * h)}` : '',
      ]
        .filter(Boolean)
        .join('  ');
      const name = handleName(mode.selected);
      return {
        title: 'FRAME CORNERS',
        tag: frame?.edit.geometry.corners?.origin === 'placed' ? 'PLACED' : 'DETECTED',
        info: `${name[0].toUpperCase()}${name.slice(1)} · ${at} px`,
        warn: frame && checkCrop(frame.edit) ? 'Detection was unsure — check every corner' : undefined,
        buttons: [
          view,
          {
            label: `Zoom ${mode.zoom}×`,
            command: 'mode.zoomIn',
            keys: keysText(['mode.zoomIn', 'mode.zoomOut']),
          } satisfies BarButton,
          {
            label: 'Next edge',
            command: 'mode.edgeOut',
            keys: keysText(['mode.edgeOut', 'mode.edgeIn']),
            disabled: k === null,
          } satisfies BarButton,
          { label: 'Detected corners', command: 'mode.reset' } satisfies BarButton,
          cancel,
          apply('Apply'),
        ],
      };
    }
  }
}

/**
 * Under the light table while a mode is open: what it's working on, and its
 * actions with their keys. ↵ applies, never accepting the frame.
 */
export function ModeBar() {
  const mode = useApp((s) => s.mode);
  const frame = useFrame(useActive().id);
  if (!mode) return null;
  const b: { title: string; tag?: string; info: string; warn?: string; buttons: BarButton[] } = bar(mode, frame);
  return (
    <div
      data-component="ModeBar"
      className="flex h-mode-bar min-w-0 flex-none items-center gap-3.5 overflow-hidden border-t border-line-subtle bg-app px-6 whitespace-nowrap"
    >
      {/* What it's working on gives way first, whole, from its end: the actions always fit. */}
      <div className="flex h-5 min-w-0 flex-1 flex-wrap items-center gap-x-3.5 gap-y-4 overflow-hidden">
        <span className="max-w-full min-w-0 truncate font-mono text-[10.5px] font-semibold tracking-[.14em] text-fg">
          {b.title}
        </span>
        {b.tag && <Badge className="text-[9px]">{b.tag}</Badge>}
        <span className="min-w-0 truncate font-mono text-small font-medium text-fg-secondary tabular-nums">
          {b.info}
        </span>
        {b.warn && <span className="min-w-0 truncate text-small text-fg">{b.warn}</span>}
      </div>
      {b.buttons.map((x) => (
        <Button
          key={x.label}
          variant={x.primary ? 'primary' : 'outline'}
          size="28"
          disabled={x.disabled}
          className="gap-2 text-small disabled:opacity-40"
          onClick={() => runRef(x.command)}
        >
          {x.label}
          <ButtonKey>{x.keys ?? keyLabel(x.command)}</ButtonKey>
        </Button>
      ))}
    </div>
  );
}
