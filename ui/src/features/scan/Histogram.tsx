import type { ReactNode } from 'react';
import { cn } from '../../lib/cn';
import { clipPct, clips, type Assessment, type HistogramChannel, type HistogramData } from '../../domain/exposure';

/**
 * One channel's well: its curve, and what's drawn over it. Neutral grey only:
 * channels are told apart by position (hard rule 6).
 */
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

/** Clipping pips at a well's feet: lit when more than 3% of pixels clip at that end. */
function ClipPips({ h, pip }: { h: HistogramData; pip: number }) {
  return (
    <>
      <div
        className={cn(
          'absolute -bottom-px -left-px border border-line-emphasis',
          clips(h.lo) ? 'bg-fg' : 'bg-transparent',
        )}
        style={{ width: pip, height: pip }}
      />
      <div
        className={cn(
          'absolute -right-px -bottom-px border border-line-emphasis',
          clips(h.hi) ? 'bg-fg' : 'bg-transparent',
        )}
        style={{ width: pip, height: pip }}
      />
    </>
  );
}

/** Review bar: 150×40 R/G/B side by side, with the exposure verdict. */
export function MiniHistogram({ h, verdict }: { h: HistogramData; verdict: Assessment }) {
  return (
    <div data-component="MiniHistogram" className="flex flex-none items-center gap-3">
      <div className="flex h-10 w-[150px] gap-[3px]">
        {h.channels.map((ch) => (
          <ChannelWell key={ch.label} ch={ch} fillOpacity={0.6}>
            <ClipPips h={h} pip={5} />
          </ChannelWell>
        ))}
      </div>
      <div className="flex w-[190px] flex-col gap-[3px]">
        <span className={cn('text-[12.5px]', verdict.warn ? 'font-medium text-fg' : 'text-fg-tertiary')}>
          {verdict.text}
        </span>
        <span className="text-[11.5px] text-fg-muted">{verdict.sub}</span>
      </div>
    </div>
  );
}

/** Edit deck: channels as a parade with labels and clipping percentages. */
export function Histogram({ h, bw, className }: { h: HistogramData; bw: boolean; className?: string }) {
  const clipCls = (v: number) => (clips(v) ? 'text-fg' : 'text-fg-faint');
  return (
    <div
      data-component="Histogram"
      data-layout="parade"
      className={cn('flex min-h-0 min-w-0 flex-col gap-2', className)}
    >
      <div className="flex items-baseline gap-2 font-mono text-[10.5px] font-medium tracking-[.08em] text-fg-muted">
        <span>HISTOGRAM</span>
        <span className="text-fg-faint">{bw ? 'LUMINANCE' : 'R · G · B'}</span>
        <div className="flex-1" />
        <span className={clipCls(h.lo)}>◂ {clipPct(h.lo)}</span>
        <span className={clipCls(h.hi)}>{clipPct(h.hi)} ▸</span>
      </div>
      <div className="flex min-h-0 flex-1 gap-1.5">
        {h.channels.map((ch) => (
          <div key={ch.label} className="flex min-w-0 flex-1 flex-col gap-1">
            <ChannelWell ch={ch} fillOpacity={0.55}>
              <ClipPips h={h} pip={6} />
            </ChannelWell>
            <div className="text-center font-mono text-[10px] font-medium text-fg-tertiary">{ch.label}</div>
          </div>
        ))}
      </div>
    </div>
  );
}
