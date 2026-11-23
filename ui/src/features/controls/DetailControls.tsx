import type { NoteTone, Row } from '../../controls/rows';
import { middleCut } from '../../domain/template';
import { cn } from '../../lib/cn';
import { DeckControl } from './DeckControl';
import { TemplateField } from './TemplateField';
import { hideTip, showTip } from '../../store/tip';
import { Button } from '../../ui';

/** A button's tip, under it, as a label's (`LabelTip`). */
const tipOn = (tip: string | undefined) =>
  tip
    ? {
        onMouseEnter: (e: { currentTarget: HTMLElement }) => showTipAt(e.currentTarget, tip),
        onFocus: (e: { currentTarget: HTMLElement }) =>
          e.currentTarget.matches(':focus-visible') && showTipAt(e.currentTarget, tip),
        onMouseLeave: hideTip,
        onBlur: hideTip,
      }
    : {};

const showTipAt = (el: HTMLElement, text: string) => {
  const r = el.getBoundingClientRect();
  showTip({ text, at: { left: r.left, top: r.top, bottom: r.bottom } });
};

const TONES = {
  accent: 'text-accent',
  fg: 'text-fg',
  soft: 'text-fg-soft',
  secondary: 'text-fg-secondary',
  tertiary: 'text-fg-tertiary',
} as const satisfies Record<NoteTone, string>;

function RowView({ row, first, labelWidth }: { row: Row; first: boolean; labelWidth: number }) {
  switch (row.type) {
    case 'group':
      return (
        <div
          data-component="ControlGroup"
          className={cn(
            'flex flex-none items-center gap-2.5 font-mono text-[9.5px] font-semibold tracking-[.12em]',
            row.all ? 'text-scope-tag' : 'text-fg-muted',
            !first && 'pt-1.5',
          )}
        >
          <span className="whitespace-nowrap">{row.text}</span>
          <span className="h-px flex-1 bg-line-subtle" />
        </div>
      );
    case 'control':
      return <DeckControl control={row.control} labelWidth={labelWidth} />;
    case 'note':
      return (
        <div className="flex min-h-6 flex-none flex-wrap items-center gap-x-2.5 gap-y-[5px]">
          <span className="text-small text-fg-tertiary" style={{ flex: `0 0 ${labelWidth}px` }}>
            {row.label}
          </span>
          <span
            className={cn(
              'min-w-0 flex-[1_1_200px] text-pretty',
              row.wrap ? 'text-small leading-[1.45]' : 'font-mono text-[11.5px] leading-[normal] font-medium',
              TONES[row.tone],
            )}
          >
            {row.text}
          </span>
        </div>
      );
    case 'line':
      return <p className="flex-none text-small leading-[1.45] text-pretty text-fg-tertiary">{row.text}</p>;
    case 'template':
      return <TemplateField row={row} labelWidth={labelWidth} />;
    case 'path':
      return (
        <div data-component="DestinationPath" className="flex min-h-6 flex-none flex-wrap items-center gap-x-2.5">
          <span className="text-small text-fg-tertiary" style={{ flex: `0 0 ${labelWidth}px` }}>
            {row.label}
          </span>
          <span title={row.path} className="min-w-0 flex-[1_1_200px] truncate font-mono text-[11.5px] text-fg-soft">
            {middleCut(row.path, 30)}
            {row.warning && <span className="text-fg"> · {row.warning}</span>}
          </span>
        </div>
      );
    case 'buttons':
      return (
        <div className="flex min-h-6 flex-none flex-wrap items-center gap-x-2.5">
          <span style={{ flex: `0 0 ${labelWidth}px` }} />
          <div className="flex flex-[1_1_200px] flex-wrap gap-1.5">
            {row.buttons.map((b) => (
              <Button
                key={b.id}
                size="24"
                data-ctl={b.id}
                data-key-scope="controls"
                {...tipOn(b.tip)}
                onClick={() => {
                  // What it said may no longer hold: the button can change with it.
                  if (b.tip) hideTip();
                  b.run();
                }}
                className="focus:focus-ring"
              >
                {b.label}
                <span className="font-mono text-[10.5px] font-medium text-fg-tertiary">{b.keys}</span>
              </Button>
            ))}
          </div>
        </div>
      );
  }
}

/**
 * A panel of controls (Edit's sidebar tabs, the Preferences sheet): its
 * rows, top to bottom. Tab and ⇧Tab move round its controls.
 */
export function DetailControls({
  rows,
  labelWidth = 96,
  className,
}: {
  rows: readonly Row[];
  labelWidth?: number;
  className?: string;
}) {
  return (
    <div data-component="DetailControls" data-ctl-panel className={cn('flex flex-col gap-2', className)}>
      {rows.map((row, i) => (
        <RowView key={row.key} row={row} first={i === 0} labelWidth={labelWidth} />
      ))}
    </div>
  );
}
