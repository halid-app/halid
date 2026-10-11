import type { NoteTone, Row } from '../../controls/rows';
import { middleCut } from '../../domain/template';
import { cn } from '../../lib/cn';
import { DeckControl, TemplateField } from '../molecules';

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
              <button
                key={b.id}
                type="button"
                data-ctl={b.id}
                data-key-scope="controls"
                onClick={b.run}
                className="flex h-6 items-center gap-2 rounded-control border border-line-strong bg-transparent px-2.5 text-small text-fg hover:bg-press focus:outline focus:outline-offset-2 focus:outline-accent"
              >
                {b.label}
                <span className="font-mono text-[10.5px] font-medium text-fg-tertiary">{b.keys}</span>
              </button>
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
