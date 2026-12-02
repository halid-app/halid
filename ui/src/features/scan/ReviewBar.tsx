import { useMemo } from 'react';
import { runCommand } from '../../commands';
import { rollExporting } from '../../domain/exportJobs';
import { REVIEW_PAGES, stripInfo } from '../../domain/ranges';
import { countAccepted, isDone } from '../../domain/states';
import { keyLabel } from '../../keys/describe';
import { helpHint } from '../../keys/hints';
import { cn } from '../../lib/cn';
import { useApp } from '../../store/app';
import { useData } from '../../store/data';
import { selectedCount } from '../../store/selection';
import { useActive, useActiveHistogram, useFrame, useOpen, useOpenStates } from '../../store/hooks';
import { Button, ButtonKey, KeyHintLine } from '../../ui';
import { StatusLine } from '../app/StatusLine';
import { FrameHeading } from './FrameHeading';
import { MiniHistogram } from './Histogram';
import { NavigatorLegend, RollNavigator } from './RollNavigator';
import { scanHints } from './scanHints';

const { go } = useApp.getState();

/** Review bottom bar (68px) and its key-hint line. */
export function ReviewBar() {
  const open = useOpen();
  const { index: active, id } = useActive();
  const frame = useFrame(id);
  const states = useOpenStates();
  const reviewMode = useApp((s) => s.reviewMode);
  const selected = useApp(selectedCount);
  const { hist, verdict } = useActiveHistogram();
  // This roll's export, beside the Export button: no marks on frames.
  const jobs = useData((d) => d.exports);
  const exporting = useMemo(() => (open ? rollExporting(jobs, open.roll) : null), [jobs, open]);
  if (!open || !frame) return null;
  const done = isDone(states);
  // The navigator outlines what accept strip takes: the frames on show.
  const per = REVIEW_PAGES[reviewMode].size(open.framesPerStrip);
  return (
    <div data-component="ReviewBar" className="flex flex-none flex-col border-t border-line-subtle bg-app">
      <div className="flex h-17 min-w-0 items-center gap-5.5 px-6">
        <div className="flex flex-none items-center gap-2.5">
          <FrameHeading frame={frame} crop={false} numberClassName="min-w-7.5" />
        </div>
        <MiniHistogram h={hist} verdict={verdict} />
        <div className="flex min-w-30 flex-1 flex-col gap-1.25">
          <RollNavigator states={states} per={per} active={active} onGo={go} height={22} />
          {/* Narrow, the legend drops from the end, whole: what doesn't fit wraps out of sight. The header has the counts. */}
          <div className="flex h-3 flex-wrap gap-x-3.5 gap-y-2 overflow-hidden font-mono text-badge leading-3 font-medium tracking-[.06em] whitespace-nowrap text-fg-tertiary">
            <span>{stripInfo(states.length, per, active, REVIEW_PAGES[reviewMode].word)}</span>
            <NavigatorLegend />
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
          size="30"
          className={cn('text-small', done && 'border border-transparent')}
          onClick={() => runCommand('export.open')}
        >
          {done ? `Export ${countAccepted(states)}` : 'Export…'}
          <ButtonKey>{keyLabel('export.open')}</ButtonKey>
        </Button>
      </div>
      <KeyHintLine
        buttons
        help={helpHint()}
        hints={scanHints(false, reviewMode, null, true, selected)}
        status={<StatusLine />}
        className="gap-1.5 px-4.5"
      />
    </div>
  );
}
