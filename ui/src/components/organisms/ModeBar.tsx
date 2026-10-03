import { runCommand } from '../../commands';
import { SURFACES } from '../../domain/controls';
import { baseText } from '../../domain/density';
import { colourText } from '../../domain/steps';
import { keyLabel, keysText } from '../../keys/describe';
import { useApp } from '../../store/app';
import { Button, ButtonKey } from '../atoms';

const label = 'font-mono text-[10.5px] font-semibold tracking-[.14em] text-fg';
const readout = 'min-w-0 truncate font-mono text-small font-medium text-fg-secondary tabular-nums';
const button = 'gap-2 text-small';

/**
 * Under the light table while a sampler is open (the handoff's `ModeBar`):
 * what the rectangle lies on or would set, and Apply or Cancel. ↵ applies,
 * never accepting the frame.
 */
export function ModeBar() {
  const sampling = useApp((s) => s.sampling);
  if (!sampling) return null;
  const { probe } = sampling;
  const base = sampling.kind === 'base';
  const onRebate = probe?.kind === 'base' && probe.on === 'rebate';
  return (
    <div
      data-component="ModeBar"
      className="flex h-mode-bar min-w-0 flex-none items-center gap-3.5 overflow-hidden border-t border-line-subtle bg-app px-6 whitespace-nowrap"
    >
      <span className={label}>{base ? 'FILM BASE' : 'NEUTRAL'}</span>
      {base && (
        <span className="inline-flex h-4 items-center rounded-badge border border-line-emphasis px-[5px] font-mono text-[9px] leading-none font-semibold tracking-[.08em] text-fg">
          ALL FRAMES
        </span>
      )}
      <span className={readout}>
        {probe?.kind === 'base'
          ? probe.base
            ? `${SURFACES[probe.on].toUpperCase()} · ${baseText(probe.base)}`
            : SURFACES[probe.on].toUpperCase()
          : probe?.kind === 'neutral'
            ? `Patch → ${colourText(probe.steps)}`
            : '—'}
      </span>
      <div className="flex-1" />
      {base && (
        <>
          <Button size="md" className={button} onClick={() => runCommand('sampling.negative')}>
            {sampling.negative ? 'Show converted' : 'Show negative'}
            <ButtonKey>{keyLabel('sampling.negative')}</ButtonKey>
          </Button>
          <Button size="md" className={button} onClick={() => runCommand('sampling.zoomIn')}>
            Zoom {sampling.zoom}×<ButtonKey>{keysText(['sampling.zoomIn', 'sampling.zoomOut'])}</ButtonKey>
          </Button>
        </>
      )}
      <Button size="md" className={button} onClick={() => runCommand('sampling.cancel')}>
        Cancel <ButtonKey>{keyLabel('sampling.cancel')}</ButtonKey>
      </Button>
      <Button
        variant="primary"
        size="md"
        disabled={base && !onRebate}
        className={`${button} disabled:opacity-40`}
        onClick={() => runCommand('sampling.apply')}
      >
        {base ? 'Use as film base' : 'Apply'} <ButtonKey>{keyLabel('sampling.apply')}</ButtonKey>
      </Button>
    </div>
  );
}
