import type { NoteTone, Row } from '../../controls/rows';
import { middleCut } from '../../domain/template';
import { cn } from '../../lib/cn';
import { DeckControl, type LabelWidth } from './DeckControl';
import { KeyDeck } from './KeyDeck';
import { ScopeTag } from './ScopeTag';
import { TemplateField } from './TemplateField';
import { hideTip } from '../../store/tip';
import { Button, ButtonKey, KeyText, Section } from '../../ui';
import { tipOn } from '../app/LabelTip';

const TONES = {
  accent: 'text-accent',
  fg: 'text-fg',
  soft: 'text-fg-soft',
  secondary: 'text-fg-secondary',
  tertiary: 'text-fg-tertiary',
} as const satisfies Record<NoteTone, string>;

function RowView({ row, first, labelWidth }: { row: Row; first: boolean; labelWidth: LabelWidth }) {
  switch (row.type) {
    case 'group':
      return (
        <div
          data-component="ControlGroup"
          className={cn(
            'flex flex-none items-center gap-2.5 font-mono text-badge font-semibold tracking-[.12em]',
            row.all ? 'text-scope-tag' : 'text-fg-muted',
            !first && 'pt-1.5',
          )}
        >
          <span className="whitespace-nowrap">
            <KeyText text={row.text} />
          </span>
          <span className="h-px flex-1 bg-line-subtle" />
        </div>
      );
    case 'control':
      return <DeckControl control={row.control} labelWidth={labelWidth} />;
    case 'note':
      return (
        <div className="flex min-h-6 flex-none flex-wrap items-center gap-x-2.5 gap-y-1.25">
          <span className={cn('shrink-0 grow-0 text-small text-fg-tertiary', labelWidth)}>{row.label}</span>
          <span
            className={cn(
              'min-w-0 flex-[1_1_--spacing(50)] text-pretty',
              row.wrap ? 'text-small leading-[1.45]' : 'font-mono text-meta leading-[normal] font-medium',
              TONES[row.tone],
            )}
          >
            <KeyText text={row.text} />
          </span>
        </div>
      );
    case 'line':
      return (
        <p className="flex-none text-small leading-[1.45] text-pretty text-fg-tertiary">
          <KeyText text={row.text} />
        </p>
      );
    case 'template':
      return <TemplateField row={row} labelWidth={labelWidth} />;
    case 'path':
      return (
        <div data-component="DestinationPath" className="flex min-h-6 flex-none flex-wrap items-center gap-x-2.5">
          <span className={cn('shrink-0 grow-0 text-small text-fg-tertiary', labelWidth)}>{row.label}</span>
          <span title={row.path} className="min-w-0 flex-[1_1_--spacing(50)] truncate font-mono text-meta text-fg-soft">
            {middleCut(row.path, 30)}
            {row.warning && <span className="text-fg"> · {row.warning}</span>}
          </span>
        </div>
      );
    case 'buttons':
      return (
        <div className="flex min-h-6 flex-none flex-wrap items-center gap-x-2.5">
          <span className={cn('shrink-0 grow-0', labelWidth)} />
          <div className="flex flex-[1_1_--spacing(50)] flex-wrap gap-1.5">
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
                {b.keys && <ButtonKey>{b.keys}</ButtonKey>}
                {b.all && <ScopeTag />}
              </Button>
            ))}
          </div>
        </div>
      );
    case 'keys':
      return <KeyDeck row={row} />;
  }
}

/** The rows under each group heading, and those before the first. */
function sections(rows: readonly Row[]) {
  const out: { group: Group | null; rows: Row[] }[] = [];
  for (const row of rows)
    if (row.type === 'group') out.push({ group: row, rows: [] });
    else if (out.length) out[out.length - 1].rows.push(row);
    else out.push({ group: null, rows: [row] });
  return out;
}

/** A group as a panel of the console, its heading set in its edge, as the Lab tab's TONE and COLOUR are. */
function Bezel({ group, rows, labelWidth }: { group: Group; rows: Row[]; labelWidth: LabelWidth }) {
  return (
    <section
      className={cn(
        'relative flex min-w-0 flex-none flex-col gap-2 rounded-control border px-2.5 pt-3 pb-2.5',
        group.all ? 'border-scope-tag-border' : 'border-line-card',
      )}
    >
      <div className="absolute inset-x-1.5 -top-1.5 flex">
        <span
          data-component="ControlGroup"
          className={cn(
            'min-w-0 truncate bg-app px-1 font-mono text-badge leading-3 font-semibold tracking-[.12em]',
            group.all ? 'text-scope-tag' : 'text-fg-muted',
          )}
        >
          <KeyText text={group.text} />
        </span>
      </div>
      {rows.map((row) => (
        <RowView key={row.key} row={row} first={false} labelWidth={labelWidth} />
      ))}
    </section>
  );
}

/** A panel of controls: Edit's sidebar tabs (`bezels`, a panel to each group), the welcome's keys. */
export function DetailControls({
  rows,
  labelWidth = 'basis-form-label',
  bezels = false,
  className,
}: {
  rows: readonly Row[];
  labelWidth?: LabelWidth;
  bezels?: boolean;
  className?: string;
}) {
  return (
    <div
      data-component="DetailControls"
      data-ctl-panel
      className={cn('flex flex-col', bezels ? 'gap-4.5 pt-1.5' : 'gap-2', className)}
    >
      {bezels
        ? sections(rows).map(({ group, rows }) =>
            group ? (
              <Bezel key={group.key} group={group} rows={rows} labelWidth={labelWidth} />
            ) : (
              rows.map((row) => <RowView key={row.key} row={row} first={false} labelWidth={labelWidth} />)
            ),
          )
        : rows.map((row, i) => <RowView key={row.key} row={row} first={i === 0} labelWidth={labelWidth} />)}
    </div>
  );
}

type Group = Extract<Row, { type: 'group' }>;

/** Preferences: each group under its heading; Tab and the arrows still go through them all. */
export function ControlSections({
  rows,
  labelWidth,
  className,
}: {
  rows: readonly Row[];
  labelWidth: LabelWidth;
  className?: string;
}) {
  const sections: { head: Group | null; rows: Row[] }[] = [];
  for (const row of rows) {
    if (row.type === 'group' || !sections.length) sections.push({ head: row.type === 'group' ? row : null, rows: [] });
    if (row.type !== 'group') sections[sections.length - 1].rows.push(row);
  }
  return (
    <div data-component="ControlSections" data-ctl-panel className={cn('flex flex-col gap-6', className)}>
      {sections.map(({ head, rows }, i) => (
        <Section
          key={head?.key ?? i}
          data-component="ControlSection"
          title={head && <KeyText text={head.text} />}
          className="gap-2"
        >
          {rows.map((row) => (
            <RowView key={row.key} row={row} first={false} labelWidth={labelWidth} />
          ))}
        </Section>
      ))}
    </div>
  );
}
