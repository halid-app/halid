import { runCommand } from '../commands';
import { Badge, Button, ButtonKey, SectionLabel, KeyHintLine, ScreenLayout } from '../ui';
import { ThumbStrip } from '../features/library/Thumbs';
import { OfflineBanner, PageHeader, UnreadableBanner } from '../features/app/PageHeader';
import { StatusLine } from '../features/app/StatusLine';
import { RollMetadataForm } from '../features/roll/RollMetadataForm';
import { ScanList } from '../features/roll/ScanList';
import { fmt } from '../domain/formats';
import { isOffline, variantOf, type FrameSummary } from '../domain/rolls';
import { STATE_LABELS } from '../domain/states';
import { keyLabel } from '../keys/describe';
import { act, helpHint, resolveHints, show, type HintSpec } from '../keys/hints';
import { SCREEN_SCOPES, type Scope } from '../keys/scopes';
import { useApp } from '../store/app';
import { useData } from '../store/data';
import { useCurRoll, usePick, useScans } from '../store/hooks';

/** While a field has focus: the form's keys. */
const FORM: HintSpec[] = [
  show('focus.next', 'next field'),
  show('focus.previous', 'previous field'),
  { keys: ['stock.previous', 'stock.next'], label: 'stock list' },
  show('stock.pick', 'choose stock'),
  show('focus.blur', 'done'),
];
const FORM_SCOPES: Scope[] = ['stockPicker', 'textInput', 'roll', 'global'];
/** "+ Add custom stock" open in the stock picker. */
const CUSTOM_STOCK: HintSpec[] = [
  show('focus.next', 'next field'),
  show('stock.addCustom', 'add stock'),
  show('stock.cancelCustom', 'back'),
];
const CUSTOM_STOCK_SCOPES: Scope[] = ['customStock', 'stockPicker', 'textInput', 'roll', 'global'];

const SCANS: HintSpec[] = [
  { keys: ['roll.down', 'roll.up'], family: 'letter', label: 'scan / variant' },
  act('roll.openVariant', 'open'),
  act('roll.setPick', 'set as pick'),
  act('roll.editFields', 'edit roll'),
  act('roll.newVariantFromAuto', 'new from auto'),
  act('roll.newVariant', 'duplicate'),
  // R; F2 too, as the shortcut sheet says.
  { keys: ['roll.rename'], family: 'letter', label: 'rename', run: 'roll.rename' },
  act('roll.changeSetup', 'change setup'),
  act('roll.removeScan', 'remove scan'),
  act('roll.deleteVariant', 'delete variant'),
  act('roll.newScan', 'new scan'),
  act('export.open', 'export'),
  act('nav.back', 'back'),
];

const { openScan, locate, askStartOver, revealSettings } = useApp.getState();
const edgeState = (f: FrameSummary) => (f.state === 'accepted' ? '' : STATE_LABELS[f.state]);

export function RollPage() {
  const roll = useCurRoll();
  const rowSel = useApp((s) => s.rowSel);
  const formFocus = useApp((s) => s.formFocus);
  const customStock = useApp((s) => !!s.stock.custom);
  const offlineScans = useData((d) => d.offline);
  const unreadable = useData((d) => d.unreadable);
  const scans = useScans(roll);
  const pick = usePick(roll);
  if (!roll) return null;
  const sel = variantOf(scans, rowSel);
  const F = fmt(roll.format);
  const th = F.sp ? 96 : 120;
  const tw = Math.round(th * F.ar);
  const hints = customStock
    ? resolveHints(CUSTOM_STOCK, CUSTOM_STOCK_SCOPES)
    : formFocus
      ? resolveHints(FORM, FORM_SCOPES)
      : resolveHints(SCANS, SCREEN_SCOPES.roll);
  const offline = isOffline(roll, offlineScans);
  const missing = roll.scans.find((s) => offlineScans[s.id]);
  const unread = roll.scans.find((s) => unreadable[s.id]);
  const problem = unread && unreadable[unread.id];

  return (
    <ScreenLayout
      label="Roll page"
      header={
        <PageHeader
          backLabel="Library"
          backKey={keyLabel('nav.up')}
          onBack={() => runCommand('nav.up')}
          title={
            <>
              <span className="text-heading font-semibold">{roll.name}</span>
              {offline && <Badge>OFFLINE</Badge>}
            </>
          }
        >
          <Button onClick={() => runCommand('export.open')}>Export…</Button>
          <Button variant="primary" className="px-3.5" onClick={() => runCommand('roll.openVariant')}>
            Open {sel.scan?.name} · {sel.variant?.name} <ButtonKey>{keyLabel('roll.openVariant')}</ButtonKey>
          </Button>
        </PageHeader>
      }
      banner={
        missing ? (
          <OfflineBanner path={missing.path} onLocate={() => void locate(roll.id)} />
        ) : (
          unread &&
          problem && (
            <UnreadableBanner
              path={unread.path}
              problem={problem}
              onShow={() => void revealSettings(unread.id)}
              onStartOver={problem.type === 'damaged' ? () => askStartOver(unread.id) : undefined}
            />
          )
        )
      }
      footer={
        <KeyHintLine
          buttons
          help={helpHint()}
          mode={formFocus ? 'EDITING' : 'SCANS'}
          hints={hints}
          status={<StatusLine />}
        />
      }
    >
      <div className="flex-1 overflow-auto">
        <div className="grid max-w-375 grid-cols-[minmax(0,1fr)_minmax(0,1.1fr)] gap-10 px-6 pt-7 pb-3">
          <RollMetadataForm roll={roll} />
          <ScanList roll={roll} scans={scans} />
        </div>
        <div className="px-6 pt-5 pb-10">
          <SectionLabel className="pb-3">
            PICK · {pick.scan?.name.toUpperCase()} · {pick.variant?.name.toUpperCase()}
          </SectionLabel>
          {pick.scan && pick.variant && (
            // Not a Tab stop (Chromium makes a scroller one): it only shows the pick's frames.
            <div tabIndex={-1} className="overflow-x-auto pb-2">
              <ThumbStrip
                scan={pick.scan.id}
                variant={pick.variant.id}
                frames={pick.frames}
                format={F}
                width={tw}
                height={th}
                gap={F.sp ? 8 : 12}
                edgeRight={edgeState}
                onFrameClick={(i) => void openScan(roll.id, i)}
              />
            </div>
          )}
        </div>
      </div>
    </ScreenLayout>
  );
}
