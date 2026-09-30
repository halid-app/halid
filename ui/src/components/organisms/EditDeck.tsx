import { useMemo } from 'react';
import { invocation, runCommand } from '../../commands';
import { correctionCommand } from '../../commands/frame';
import { assess } from '../../domain/exposure';
import { fmt } from '../../domain/formats';
import { DETAIL_TABS } from '../../domain/types';
import { keyLabel } from '../../keys/describe';
import { cn } from '../../lib/cn';
import { histogram } from '../../mock/preview';
import { useApp } from '../../store/app';
import { useCurFrames, useCurRoll } from '../../store/hooks';
import { Button, StateBadge } from '../atoms';
import { ExposureReadout, Histogram, KeyHintLine, RollNavigator, StepReadout, StepReadoutLarge } from '../molecules';
import { DetailControls } from './DetailControls';
import { stripInfo } from './ReviewBar';
import { scanHints } from './scanHints';

/** Edit deck (214px): tabs and controls, histogram, frame and actions. */
export function EditDeck() {
  const roll = useCurRoll();
  const frames = useCurFrames();
  const active = Math.min(
    useApp((s) => s.active),
    frames.length - 1,
  );
  const before = useApp((s) => s.before);
  const tab = useApp((s) => s.detailTab);
  const go = useApp.getState().go;
  const frame = frames[active];
  const per = fmt(roll).per;
  const hist = useMemo(() => histogram(roll, frame, before), [roll, frame, before]);
  return (
    <div data-component="EditDeck" className="flex h-deck-a flex-none flex-col border-t border-line-subtle bg-app">
      <div className="grid min-h-0 flex-1 grid-cols-[minmax(0,1.45fr)_minmax(0,1fr)_minmax(0,.9fr)] grid-rows-[minmax(0,1fr)]">
        <div className="flex min-h-0 min-w-0 flex-col gap-3 overflow-hidden border-r border-line-subtle px-6 pt-2.5 pb-3">
          <div className="flex min-w-0 flex-none items-center gap-2.5 border-b border-line-subtle">
            <div className="flex min-w-0 flex-[1_1_auto] scrollbar-none gap-0.5 overflow-x-auto" role="tablist">
              {DETAIL_TABS.map((t) => (
                <button
                  key={t}
                  type="button"
                  role="tab"
                  aria-selected={t === tab}
                  onClick={() => runCommand('edit.tab', { tab: t })}
                  className={cn(
                    'flex h-7 flex-none items-center gap-[5px] border-0 border-b-2 bg-transparent px-2 text-small hover:text-fg',
                    t === tab ? 'border-accent text-fg' : 'border-transparent text-fg-muted',
                  )}
                >
                  <span className="font-mono text-[10px] text-fg-faint">
                    {keyLabel(invocation('edit.tab', { tab: t }))}
                  </span>
                  {t}
                </button>
              ))}
            </div>
            {tab !== 'Lab' && (
              <StepReadout
                roll={roll}
                steps={frame.steps}
                className="min-w-0 flex-[0_100_auto] flex-nowrap gap-1.5 overflow-hidden"
              />
            )}
          </div>
          {tab === 'Lab' ? (
            <StepReadoutLarge
              roll={roll}
              steps={frame.steps}
              keyOf={(k, direction) => keyLabel(correctionCommand(k, direction), ['edit'])}
              onStep={(k, direction) => runCommand(correctionCommand(k, direction))}
            />
          ) : (
            <DetailControls tab={tab} roll={roll} frame={frame} />
          )}
        </div>
        <Histogram h={hist} bw={roll.bw} className="border-r border-line-subtle px-5 pt-3.5 pb-3" />
        <div className="flex min-w-0 flex-col gap-2.5 px-5 pt-3.5 pb-3">
          <div className="flex items-center gap-2.5">
            <span className="font-mono text-[10.5px] font-medium tracking-[.08em] text-fg-muted">FRAME</span>
            <span className="font-mono text-[22px] leading-none font-medium text-fg">{frame.n}</span>
            <StateBadge state={frame.state} />
            <div className="flex-1" />
            <span className="font-mono text-[10.5px] font-medium text-fg-muted">
              {stripInfo(frames.length, per, active, (i) => frames[i].n)}
            </span>
          </div>
          <ExposureReadout ev={hist.ev} verdict={assess(hist)} />
          <RollNavigator frames={frames} per={per} active={active} onGo={go} height={26} />
          <div className="mt-auto grid grid-cols-[1.4fr_1fr_1fr_1fr] gap-1.5">
            <Button
              variant="primary"
              size="lg"
              className="px-0 text-small"
              onClick={() => runCommand('frame.acceptNext')}
            >
              Accept {keyLabel('frame.acceptNext')}
            </Button>
            <Button size="lg" className="px-0 text-[11.5px]" onClick={() => runCommand('frame.copyPrevious')}>
              Prev {keyLabel('frame.copyPrevious')}
            </Button>
            <Button size="lg" className="px-0 text-[11.5px]" onClick={() => runCommand('frame.skip')}>
              Skip {keyLabel('frame.skip')}
            </Button>
            <Button size="lg" className="px-0 text-[11.5px]" onClick={() => runCommand('frame.reset')}>
              Auto {keyLabel('frame.reset')}
            </Button>
          </div>
        </div>
      </div>
      <KeyHintLine buttons hints={scanHints(true, 'grid')} />
    </div>
  );
}
