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
import { Badge, Button, ButtonKey, KeyHintLine } from '../../ui';
import { StatusLine } from '../app/StatusLine';
import { ExposureVerdict, MiniHistogram } from './Histogram';
import { FrameNotes } from './FrameNotes';
import { Readout } from './Readout';
import { StateBadge } from './StateBadge';
import { correctionsText } from '../../domain/steps';
import { EFFECTS, tryText } from '../../domain/exposure';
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
  const steps = correctionsText(open.variant.meta.filmType, frame.steps);
  const tried = tryText(verdict, (r) => EFFECTS[r.effect]);
  return (
    <div data-component="ReviewBar" className="flex flex-none flex-col border-t border-line-subtle bg-app">
      {/* Fixed widths up to the navigator: what's read on every frame stays where it is (§10). */}
      <div className="flex h-17 min-w-0 items-stretch pr-6">
        <Readout
          size="bar"
          label="Frame"
          className="w-22 border-l-0 pl-6"
          valueClassName="gap-1 font-mono text-readout-m font-medium text-fg"
        >
          <span aria-hidden className="text-small text-accent">
            ▲
          </span>
          {frame.index}
        </Readout>
        {/* Narrow, the notes drop from the end, whole: what doesn't fit wraps out of sight. */}
        <Readout
          size="bar"
          label="State"
          className="w-44"
          valueClassName="flex-wrap content-start gap-y-9 overflow-hidden pt-2.5"
        >
          <StateBadge edit={frame.edit} />
          {/* CHECK CROP is in the caption above, but Single has none. */}
          <FrameNotes frame={frame} crop={reviewMode === 'single'} />
          {/* Dropped first when there's no room: the hint line says how many an accept takes too. */}
          {selected > 1 && (
            <Badge tone="info" data-part="selected">
              {selected} SELECTED
            </Badge>
          )}
        </Readout>
        <Readout
          size="bar"
          label="Steps"
          title={steps || undefined}
          className="w-32"
          valueClassName="font-mono text-caption font-medium tabular-nums"
        >
          {steps ? (
            <span data-component="StepReadout" className="truncate text-accent">
              {steps}
            </span>
          ) : (
            <span className="text-fg-faint">—</span>
          )}
        </Readout>
        <Readout size="bar" label="Exposure" title={[verdict.text, tried].filter(Boolean).join(' · ')} className="w-56">
          <ExposureVerdict verdict={verdict} />
        </Readout>
        {/* The first to go when the window is narrow: the verdict says what it shows. */}
        <Readout size="bar" label="Histogram" className="max-xl:hidden">
          <MiniHistogram h={hist} />
        </Readout>
        <Readout
          size="bar"
          label={
            // Narrow, the legend drops whole: part of it would mislabel the ticks.
            <span className="flex h-3.5 min-w-0 flex-1 flex-wrap items-center gap-x-4 gap-y-4 overflow-hidden">
              <span>Roll · {stripInfo(states.length, per, active, REVIEW_PAGES[reviewMode].word)}</span>
              <span className="flex flex-none gap-3">
                <NavigatorLegend />
              </span>
            </span>
          }
          className="min-w-30 flex-1"
          valueClassName="block"
        >
          <RollNavigator states={states} per={per} active={active} onGo={go} height={22} />
        </Readout>
        {/* While this roll exports, its progress heads the button: nothing is drawn on the frames. */}
        <Readout
          size="bar"
          label={exporting && <span className="text-fg-soft">{exporting.text}</span>}
          title={exporting?.title}
          className="pr-0 pl-5"
        >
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
        </Readout>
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
