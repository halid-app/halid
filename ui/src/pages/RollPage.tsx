import { runCommand } from '../commands';
import { Badge, Button, SectionLabel } from '../components/atoms';
import { KeyHintLine } from '../components/molecules';
import { FilmStrip, OfflineBanner, PageHeader, RollMetadataForm, ScanList } from '../components/organisms';
import { ScreenLayout } from '../components/templates/ScreenLayout';
import { fmt } from '../domain/formats';
import { pickFrames, variantAt } from '../domain/rolls';
import { keyLabel } from '../keys/describe';
import { act, resolveHints, show, type HintSpec } from '../keys/hints';
import { screenScopes, type Scope } from '../keys/scopes';
import { useApp } from '../store/app';
import { useCurRoll } from '../store/hooks';

/** While a field has focus: the form's keys. */
const FORM: HintSpec[] = [
  show('focus.next', 'next field'),
  show('focus.previous', 'previous field'),
  { keys: ['stock.previous', 'stock.next'], label: 'stock list' },
  show('stock.pick', 'choose stock'),
  show('focus.blur', 'done'),
];
const FORM_SCOPES: Scope[] = ['stockPicker', 'textInput', 'roll', 'global'];

const SCANS: HintSpec[] = [
  { keys: ['roll.down', 'roll.up'], family: 'letter', label: 'scan / variant' },
  act('roll.openVariant', 'open'),
  act('roll.setPick', 'set as pick'),
  act('roll.editFields', 'edit roll'),
  act('roll.newVariant', 'new variant'),
  act('roll.deleteVariant', 'delete variant'),
  act('roll.newScan', 'new scan'),
  act('export.open', 'export'),
  act('nav.back', 'back'),
];

export function RollPage() {
  const roll = useCurRoll();
  const rowSel = useApp((s) => s.rowSel);
  const formFocus = useApp((s) => s.formFocus);
  const a = useApp.getState();
  const sel = variantAt(roll, rowSel);
  const pick = variantAt(roll, roll.pick);
  const frames = pickFrames(roll);
  const F = fmt(roll);
  const th = F.sp ? 96 : 120;
  const tw = Math.round(th * F.ar);
  const hints = formFocus ? resolveHints(FORM, FORM_SCOPES) : resolveHints(SCANS, screenScopes('roll'));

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
              {roll.offline && <Badge>OFFLINE</Badge>}
            </>
          }
        >
          <Button onClick={() => runCommand('export.open')}>Export…</Button>
          <Button variant="primary" className="px-3.5" onClick={() => runCommand('roll.openVariant')}>
            Open {sel.scan.name} · {sel.variant.name} {keyLabel('roll.openVariant')}
          </Button>
        </PageHeader>
      }
      banner={roll.offline && <OfflineBanner path={roll.path} onLocate={() => a.locate(roll.id)} />}
      footer={<KeyHintLine buttons mode={formFocus ? 'EDITING' : 'SCANS'} hints={hints} />}
    >
      <div className="flex-1 overflow-auto">
        <div className="grid max-w-[1500px] grid-cols-[minmax(0,1fr)_minmax(0,1.1fr)] gap-10 px-6 pt-7 pb-3">
          <RollMetadataForm roll={roll} />
          <ScanList roll={roll} />
        </div>
        <div className="px-6 pt-5 pb-10">
          <SectionLabel className="pb-3">
            PICK · {pick.scan.name.toUpperCase()} · {pick.variant.name.toUpperCase()}
          </SectionLabel>
          <div className="overflow-x-auto pb-2">
            <FilmStrip
              roll={roll}
              items={frames.map((frame, index) => ({ frame, index }))}
              width={tw}
              height={th}
              gap={F.sp ? 8 : 12}
              sprockets={F.sp}
              lazy
              edgeRight={(f) => (f.state === 'ACCEPTED' ? '' : f.state)}
              onFrameClick={(i) => a.openScan(roll.id, i)}
            />
          </div>
        </div>
      </div>
    </ScreenLayout>
  );
}
