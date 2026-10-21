import { useMemo } from 'react';
import { runCommand } from '../../commands';
import { rollExporting } from '../../domain/exportJobs';
import { assess, EMPTY_HISTOGRAM, histogramData, NOT_RENDERED } from '../../domain/exposure';
import { countAccepted, isDone, stateCounts } from '../../domain/states';
import { keyLabel } from '../../keys/describe';
import { cn } from '../../lib/cn';
import { useApp } from '../../store/app';
import { useData } from '../../store/data';
import { selectedRange } from '../../store/selection';
import { useActive, useFrame, useOpen, useOpenStates } from '../../store/hooks';
import { Badge, Button, ButtonKey, FrameProblemNote, RawMissingNote, StateBadge } from '../atoms';
import { KeyHintLine, MiniHistogram, RollNavigator } from '../molecules';
import { scanHints } from './scanHints';

/** "STRIP 3/6 · 13–18". */
export function stripInfo(n: number, per: number, active: number) {
  const st = Math.floor(active / per);
  const count = Math.ceil(n / per);
  return `STRIP ${st + 1}/${count} · ${st * per + 1}–${Math.min(n, st * per + per)}`;
}

const { go } = useApp.getState();

/** The active frame's histogram and verdict, from its latest render; no verdict before one. */
export function useActiveHistogram() {
  const frame = useFrame(useActive().id);
  const stats = frame?.stats;
  return useMemo(() => {
    if (!stats) return { hist: EMPTY_HISTOGRAM, verdict: NOT_RENDERED, rendered: false };
    const hist = histogramData(stats);
    return { hist, verdict: assess(hist), rendered: true };
  }, [stats]);
}

/** Review bottom bar (68px) and its key-hint line. */
export function ReviewBar() {
  const open = useOpen();
  const { index: active, id } = useActive();
  const frame = useFrame(id);
  const states = useOpenStates();
  const reviewMode = useApp((s) => s.reviewMode);
  // Several frames (FR-ROLL-03).
  const selected = useApp((s) => (([lo, hi]) => hi - lo + 1)(selectedRange(s)));
  const { hist, verdict } = useActiveHistogram();
  // This roll's export, beside the Export button: no marks on frames (v7).
  const jobs = useData((d) => d.exports);
  const exporting = useMemo(() => (open ? rollExporting(jobs, open.roll) : null), [jobs, open]);
  if (!open || !frame) return null;
  const per = open.framesPerStrip;
  const counts = stateCounts(states);
  const done = isDone(states);
  return (
    <div data-component="ReviewBar" className="flex flex-none flex-col border-t border-line-subtle bg-app">
      <div className="flex h-[68px] min-w-0 items-center gap-[22px] px-6">
        <div className="flex flex-none items-center gap-2.5">
          <span className="font-mono text-[10.5px] font-medium tracking-[.08em] text-fg-muted">FRAME</span>
          <span className="min-w-[30px] font-mono text-[22px] leading-none font-medium text-fg">{frame.index}</span>
          <StateBadge edit={frame.edit} />
          {selected > 1 && (
            <Badge tone="info" data-part="selected">
              {selected} SELECTED
            </Badge>
          )}
          {frame.missing && <RawMissingNote />}
          {frame.problem && <FrameProblemNote problem={frame.problem} />}
        </div>
        <MiniHistogram h={hist} verdict={verdict} />
        <div className="flex min-w-[120px] flex-1 flex-col gap-[5px]">
          <RollNavigator states={states} per={per} active={active} onGo={go} height={22} />
          {/* Narrow, the counts drop from the end, whole: what doesn't fit wraps out of sight. */}
          <div className="flex h-3 flex-wrap gap-x-3.5 gap-y-2 overflow-hidden font-mono text-badge leading-3 font-medium tracking-[.06em] whitespace-nowrap text-fg-muted">
            <span>{stripInfo(states.length, per, active)}</span>
            <span>▮ ACCEPTED {counts.accepted}</span>
            <span>▪ CORRECTED {counts.corrected}</span>
            <span>▫ AUTO {counts.auto}</span>
            <span>□ SKIPPED {counts.skipped}</span>
          </div>
        </div>
        {exporting && (
          <span
            title={exporting.title}
            className="flex-none font-mono text-badge font-semibold tracking-[.12em] text-fg-soft tabular-nums"
          >
            {exporting.text}
          </span>
        )}
        {/* Outlined until every frame is accepted or skipped, then an orange "Export N". */}
        <Button
          variant={done ? 'primary' : 'outline'}
          size="lg"
          className={cn('text-small', done && 'border border-transparent')}
          onClick={() => runCommand('export.open')}
        >
          {done ? `Export ${countAccepted(states)}` : 'Export…'}
          <ButtonKey>{keyLabel('export.open')}</ButtonKey>
        </Button>
      </div>
      <KeyHintLine buttons hints={scanHints(false, reviewMode)} className="gap-1.5 px-[18px]" />
    </div>
  );
}
