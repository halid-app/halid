import { useMemo } from 'react';
import { runCommand } from '../../commands';
import { fmt } from '../../domain/formats';
import { countAccepted, isRollDone, stateCounts } from '../../domain/frames';
import { cn } from '../../lib/cn';
import { assess } from '../../domain/exposure';
import { keyLabel } from '../../keys/describe';
import { histogram } from '../../mock/preview';
import { useApp } from '../../store/app';
import { useCurFrames, useCurRoll } from '../../store/hooks';
import { Button, ButtonKey, StateBadge } from '../atoms';
import { KeyHintLine, MiniHistogram, RollNavigator } from '../molecules';
import { scanHints } from './scanHints';

/** "STRIP 3/6 · 13–18". */
export function stripInfo(n: number, per: number, active: number, numberAt: (i: number) => number) {
  const st = Math.floor(active / per);
  const count = Math.ceil(n / per);
  return `STRIP ${st + 1}/${count} · ${numberAt(st * per)}–${numberAt(Math.min(n - 1, st * per + per - 1))}`;
}

/** Review bottom bar (68px) and its key-hint line. */
export function ReviewBar() {
  const roll = useCurRoll();
  const frames = useCurFrames();
  const active = Math.min(
    useApp((s) => s.active),
    frames.length - 1,
  );
  const before = useApp((s) => s.before);
  const reviewMode = useApp((s) => s.reviewMode);
  const { go } = useApp.getState();
  const frame = frames[active];
  const per = fmt(roll).per;
  const hist = useMemo(() => histogram(roll, frame, before), [roll, frame, before]);
  const verdict = assess(hist);
  const counts = stateCounts(frames);
  const done = isRollDone(frames);
  return (
    <div data-component="ReviewBar" className="flex flex-none flex-col border-t border-line-subtle bg-app">
      <div className="flex h-[68px] min-w-0 items-center gap-[22px] px-6">
        <div className="flex flex-none items-center gap-2.5">
          <span className="font-mono text-[10.5px] font-medium tracking-[.08em] text-fg-muted">FRAME</span>
          <span className="min-w-[30px] font-mono text-[22px] leading-none font-medium text-fg">{frame.n}</span>
          <StateBadge state={frame.state} />
        </div>
        <MiniHistogram h={hist} verdict={verdict} />
        <div className="flex min-w-[120px] flex-1 flex-col gap-[5px]">
          <RollNavigator frames={frames} per={per} active={active} onGo={go} height={22} />
          <div className="flex gap-3.5 overflow-hidden font-mono text-badge font-medium tracking-[.06em] whitespace-nowrap text-fg-muted">
            <span>{stripInfo(frames.length, per, active, (i) => frames[i].n)}</span>
            <span>▮ ACCEPTED {counts.accepted}</span>
            <span>▪ CORRECTED {counts.corrected}</span>
            <span>▫ AUTO {counts.auto}</span>
            <span>□ SKIPPED {counts.skipped}</span>
          </div>
        </div>
        {/* Outlined until every frame is accepted or skipped, then an orange "Export N". */}
        <Button
          variant={done ? 'primary' : 'outline'}
          size="lg"
          className={cn('text-small', done && 'border border-transparent')}
          onClick={() => runCommand('export.open')}
        >
          {done ? `Export ${countAccepted(frames)}` : 'Export…'}
          <ButtonKey>{keyLabel('export.open')}</ButtonKey>
        </Button>
      </div>
      <KeyHintLine buttons hints={scanHints(false, reviewMode)} className="gap-1.5 px-[18px]" />
    </div>
  );
}
