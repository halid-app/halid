import type { ReactNode } from 'react';
import { cn } from '../../lib/cn';
import { keyLabel } from '../../keys/describe';
import {
  clipPct,
  EFFECTS,
  tryText,
  type Assessment,
  type HistogramChannel,
  type HistogramData,
} from '../../domain/exposure';

/** One channel well. Neutral grey only: channels are told apart by position. */
export function ChannelWell({
  ch,
  fillOpacity,
  children,
}: {
  ch: HistogramChannel;
  fillOpacity: number;
  children?: ReactNode;
}) {
  return (
    <div className="relative min-h-0 flex-1 border border-well-line bg-well">
      <svg viewBox="0 0 192 64" preserveAspectRatio="none" className="absolute inset-0 size-full" aria-hidden>
        <path
          d={ch.path}
          className="fill-line-emphasis stroke-fg-soft"
          fillOpacity={fillOpacity}
          strokeWidth={1}
          vectorEffect="non-scaling-stroke"
        />
      </svg>
      {children}
    </div>
  );
}

/** Clipping pips: lit where the verdict says that end clips. */
function ClipPips({ h, pip }: { h: HistogramData; pip: number }) {
  return (
    <>
      <div
        className={cn(
          'absolute -bottom-px -left-px border border-line-emphasis',
          h.clipsLo ? 'bg-fg' : 'bg-transparent',
        )}
        style={{ width: pip, height: pip }}
      />
      <div
        className={cn(
          'absolute -right-px -bottom-px border border-line-emphasis',
          h.clipsHi ? 'bg-fg' : 'bg-transparent',
        )}
        style={{ width: pip, height: pip }}
      />
    </>
  );
}

/** Review bar: 150×40 R/G/B side by side, with the exposure verdict. */
export function MiniHistogram({ h, verdict }: { h: HistogramData; verdict: Assessment }) {
  return (
    // Narrow, the verdict wraps out of sight before anything else in the bar gives way.
    <div
      data-component="MiniHistogram"
      className="flex h-10 min-w-37.5 flex-[0_1_auto] flex-wrap items-center gap-x-3 overflow-hidden"
    >
      <div className="flex h-10 w-37.5 gap-0.75">
        {h.channels.map((ch) => (
          <ChannelWell key={ch.label} ch={ch} fillOpacity={0.6}>
            <ClipPips h={h} pip={5} />
          </ChannelWell>
        ))}
      </div>
      <div className="flex w-47.5 flex-col gap-0.75">
        <span className={cn('text-control', verdict.warn ? 'font-medium text-fg' : 'text-fg-tertiary')}>
          {verdict.text}
        </span>
        <span className="text-meta text-fg-tertiary">
          {/* The steps are Edit's: Review changes no frame (FR-LAB-20). */}
          {tryText(verdict, (r) => EFFECTS[r.effect], ` in Edit (${keyLabel('view.toggleEdit', ['scan'])})`)}
        </span>
      </div>
    </div>
  );
}

/** Edit deck: channels as a parade with labels and clipping percentages. */
export function Histogram({ h, bw, className }: { h: HistogramData; bw: boolean; className?: string }) {
  const clipCls = (clips: boolean) => (clips ? 'text-fg' : 'text-fg-tertiary');
  return (
    <div
      data-component="Histogram"
      data-layout="parade"
      className={cn('flex min-h-0 min-w-0 flex-col gap-2', className)}
    >
      <div className="flex items-baseline gap-2 font-mono text-label font-medium tracking-[.08em] text-fg-muted">
        <span>HISTOGRAM</span>
        <span>{bw ? 'LUMINANCE' : 'R · G · B'}</span>
        <div className="flex-1" />
        <span className={clipCls(h.clipsLo)}>◂ {clipPct(h.lo)}</span>
        <span className={clipCls(h.clipsHi)}>{clipPct(h.hi)} ▸</span>
      </div>
      <div className="flex min-h-0 flex-1 gap-1.5">
        {h.channels.map((ch) => (
          <div key={ch.label} className="flex min-w-0 flex-1 flex-col gap-1">
            <ChannelWell ch={ch} fillOpacity={0.55}>
              <ClipPips h={h} pip={6} />
            </ChannelWell>
            <div className="text-center font-mono text-micro font-medium text-fg-tertiary">{ch.label}</div>
          </div>
        ))}
      </div>
    </div>
  );
}
