import { runCommand } from '../commands';
import { Badge, Button, ButtonKey, SectionLabel, KeyHintLine, Note, Readout, ScreenLayout } from '../ui';
import { ThumbStrip } from '../features/library/Thumbs';
import { HeaderActions, OfflineBanner, PageHeader, UnreadableBanner } from '../features/app/PageHeader';
import { StatusLine } from '../features/app/StatusLine';
import { RollConversion } from '../features/roll/RollConversion';
import { RollMetadataForm } from '../features/roll/RollMetadataForm';
import { useRollHints } from '../features/roll/rollHints';
import { ScanList } from '../features/roll/ScanList';
import { fmt } from '../domain/formats';
import { isOffline, sameVariant, summaryFrames, variantOf, type FrameSummary } from '../domain/rolls';
import { acceptedText, stateCounts, STATE_LABELS } from '../domain/states';
import { shotText } from '../domain/dates';
import { keyLabel } from '../keys/describe';
import { helpHint } from '../keys/hints';
import { useApp } from '../store/app';
import { useData } from '../store/data';
import { useCurRoll, useScans } from '../store/hooks';

const { openVariant, askStartOver, revealSettings } = useApp.getState();
const edgeState = (f: FrameSummary) => (f.state === 'accepted' ? '' : STATE_LABELS[f.state]);

/** The roll page (§10.4): the selected variant's strip first, its conversion under it, then the scans and the roll. */
export function RollPage() {
  const roll = useCurRoll();
  const rowSel = useApp((s) => s.rowSel);
  const offlineScans = useData((d) => d.offline);
  const offline = useData((d) => !!roll && isOffline(d.view, roll.id));
  const unreadable = useData((d) => d.unreadable);
  const scans = useScans(roll);
  const { hints, editing } = useRollHints();
  if (!roll) return null;
  const sel = variantOf(scans, rowSel);
  const frames = summaryFrames(sel.scan, sel.variant);
  const isPick = !!sel.scan && !!sel.variant && sameVariant(roll.pick, { scan: sel.scan.id, variant: sel.variant.id });
  const F = fmt(roll.format);
  const th = F.sp ? 96 : 120;
  const tw = Math.round(th * F.ar);
  // Every scan with a problem says so: one offline mustn't hide another's damage.
  const missing = roll.scans.filter((s) => offlineScans[s.id]);
  const unread = roll.scans.flatMap((s) => (unreadable[s.id] ? [{ scan: s, problem: unreadable[s.id] }] : []));

  return (
    <ScreenLayout
      label="Roll page"
      header={
        <PageHeader back="Library">
          <Readout
            label="Roll"
            title={roll.name}
            className="flex-[0_1_auto] pl-1"
            valueClassName="font-semibold text-fg"
          >
            <span className="min-w-0 truncate">{roll.name}</span>
          </Readout>
          <Readout label="Stock" className="max-lg:hidden">
            {roll.stock?.name ?? 'No stock'}
          </Readout>
          <Readout label="Format">{F.label}</Readout>
          <Readout label="Shot" className="max-xl:hidden">
            {shotText(roll.shot) || '—'}
          </Readout>
          <Readout label="Notes" className="flex-[1_1_0]">
            {offline ? <Note>OFFLINE</Note> : <span className="text-fg-faint">—</span>}
          </Readout>
          {sel.variant && (
            <>
              <Readout label="Accepted" part="accepted" valueClassName="font-mono font-medium text-fg tabular-nums">
                {acceptedText(sel.variant.states, frames.length)}
              </Readout>
              <Readout label="Skipped" part="skipped" valueClassName="font-mono font-medium text-fg tabular-nums">
                {stateCounts(sel.variant.states).skipped}
              </Readout>
            </>
          )}
          <HeaderActions>
            <Button variant="ghost" tabIndex={-1} onClick={() => runCommand('export.open')}>
              Export… <ButtonKey>{keyLabel('export.open')}</ButtonKey>
            </Button>
            <Button variant="primary" tabIndex={-1} className="px-3.5" onClick={() => runCommand('roll.openVariant')}>
              Open {sel.scan?.name} · {sel.variant?.name} <ButtonKey>{keyLabel('roll.openVariant')}</ButtonKey>
            </Button>
          </HeaderActions>
        </PageHeader>
      }
      banner={
        missing.length + unread.length > 0 && (
          <>
            {missing.map((s) => (
              <OfflineBanner
                key={s.id}
                path={s.path}
                onLocate={() => runCommand('roll.locate', { id: roll.id, scan: s.id })}
              />
            ))}
            {unread.map(({ scan, problem }) => (
              <UnreadableBanner
                key={scan.id}
                path={scan.path}
                problem={problem}
                onShow={() => void revealSettings(scan.id)}
                onStartOver={problem.type === 'damaged' ? () => askStartOver(scan.id) : undefined}
              />
            ))}
          </>
        )
      }
      footer={
        <KeyHintLine help={helpHint()} mode={editing ? 'EDITING' : 'SCANS'} hints={hints} status={<StatusLine />} />
      }
    >
      <div className="flex-1 overflow-auto">
        <section data-component="VariantStrip" className="px-6 pt-5">
          <div className="flex items-baseline gap-3 pb-3">
            <SectionLabel>
              {sel.scan?.name.toUpperCase()} · {sel.variant?.name.toUpperCase()}
            </SectionLabel>
            {isPick && (
              <Badge tone="solid" size="inline">
                PICK
              </Badge>
            )}
          </div>
          {sel.scan && sel.variant && (
            // Not a Tab stop (Chromium makes a scroller one): it only shows the variant's frames.
            <div tabIndex={-1} className="overflow-x-auto pb-2">
              <ThumbStrip
                scan={sel.scan.id}
                variant={sel.variant.id}
                frames={frames}
                format={F}
                width={tw}
                height={th}
                gap={F.sp ? 8 : 12}
                edgeRight={edgeState}
                onFrameClick={(i) =>
                  sel.scan &&
                  sel.variant &&
                  void openVariant(roll.id, { scan: sel.scan.id, variant: sel.variant.id }, i)
                }
              />
            </div>
          )}
        </section>
        <div className="grid max-w-375 grid-cols-[minmax(0,1fr)_minmax(0,1.1fr)] gap-10 px-6 pt-6 pb-10">
          <div className="flex min-w-0 flex-col gap-8">
            <RollConversion />
            <RollMetadataForm roll={roll} />
          </div>
          <ScanList roll={roll} scans={scans} />
        </div>
      </div>
    </ScreenLayout>
  );
}
