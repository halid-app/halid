import { invocation, runCommand } from '../../commands';
import { correctionCommand } from '../../commands/frame';
import { assess } from '../../domain/exposure';
import { DETAIL_TABS } from '../../domain/types';
import { keyLabel } from '../../keys/describe';
import { cn } from '../../lib/cn';
import { useApp } from '../../store/app';
import { useActive, useCurRoll, useFrame, useOpen, useOpenStates } from '../../store/hooks';
import { Button, StateBadge } from '../atoms';
import { ExposureReadout, Histogram, KeyHintLine, RollNavigator, StepReadout, StepReadoutLarge } from '../molecules';
import { DetailControls } from './DetailControls';
import { stripInfo, useActiveHistogram } from './ReviewBar';
import { scanHints } from './scanHints';

const { go } = useApp.getState();

/** Edit deck (214px): tabs and controls, histogram, frame and actions. */
export function EditDeck() {
  const roll = useCurRoll();
  const open = useOpen();
  const { index: active, id } = useActive();
  const frame = useFrame(id);
  const states = useOpenStates();
  const tab = useApp((s) => s.detailTab);
  const hist = useActiveHistogram();
  if (!open || !frame || !roll) return null;
  const film = open.variant.meta.filmType;
  const per = open.framesPerStrip;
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
                film={film}
                steps={frame.edit.lab}
                className="min-w-0 flex-[0_100_auto] flex-nowrap gap-1.5 overflow-hidden"
              />
            )}
          </div>
          {tab === 'Lab' ? (
            <StepReadoutLarge
              film={film}
              steps={frame.edit.lab}
              keyOf={(k, direction) => keyLabel(correctionCommand(k, direction), ['edit'])}
              onStep={(k, direction) => runCommand(correctionCommand(k, direction))}
            />
          ) : (
            <DetailControls tab={tab} roll={roll} film={film} steps={frame.edit.lab} />
          )}
        </div>
        <Histogram h={hist} bw={film === 'bw'} className="border-r border-line-subtle px-5 pt-3.5 pb-3" />
        <div className="flex min-w-0 flex-col gap-2.5 px-5 pt-3.5 pb-3">
          <div className="flex items-center gap-2.5">
            <span className="font-mono text-[10.5px] font-medium tracking-[.08em] text-fg-muted">FRAME</span>
            <span className="font-mono text-[22px] leading-none font-medium text-fg">{frame.index}</span>
            <StateBadge state={frame.edit.state} />
            <div className="flex-1" />
            <span className="font-mono text-[10.5px] font-medium text-fg-muted">
              {stripInfo(states.length, per, active)}
            </span>
          </div>
          <ExposureReadout ev={hist.ev} verdict={assess(hist)} />
          <RollNavigator states={states} per={per} active={active} onGo={go} height={26} />
          <div className="mt-auto grid grid-cols-[1.4fr_1fr_1fr_1fr] gap-1.5">
            <Button variant="primary" size="lg" className="px-0 text-small" onClick={() => runCommand('frame.accept')}>
              Accept {keyLabel('frame.accept')}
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
