import { Badge, Button, SectionLabel } from '../components/atoms';
import { KeyHintLine, type KeyHint } from '../components/molecules';
import { FilmStrip, OfflineBanner, PageHeader, RollMetadataForm, ScanList } from '../components/organisms';
import { ScreenLayout } from '../components/templates/ScreenLayout';
import { fmt } from '../domain/formats';
import { pickFrames, variantAt } from '../domain/rolls';
import { useApp } from '../store/app';
import { focusById, IDS } from '../store/dom';
import { useCurRoll } from '../store/hooks';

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
  const hints: KeyHint[] = formFocus
    ? [
        { k: 'Tab', t: 'next field' },
        { k: '⇧ Tab', t: 'previous field' },
        { k: '↑ ↓', t: 'stock list' },
        { k: '↵', t: 'choose stock' },
        { k: 'Esc', t: 'done' },
      ]
    : [
        { k: 'j k', t: 'scan / variant' },
        { k: '↵', t: 'open', onClick: a.openSelVariant },
        { k: 'P', t: 'set as pick', onClick: a.setPick },
        { k: 'i', t: 'edit roll', onClick: () => focusById(IDS.rollName) },
        { k: 'Ctrl D', t: 'new variant', onClick: a.newVariant },
        { k: '⌫', t: 'delete variant', onClick: a.askDelVar },
        { k: 'Ctrl I', t: 'new scan', onClick: () => a.goImport('existing', roll.id) },
        { k: 'Ctrl E', t: 'export', onClick: a.openExport },
        { k: 'Esc', t: 'back', onClick: () => a.goPrev() },
      ];

  return (
    <ScreenLayout
      label="Roll page"
      header={
        <PageHeader
          backLabel="Library"
          backKey="Ctrl ["
          onBack={a.back}
          title={
            <>
              <span className="text-heading font-semibold">{roll.name}</span>
              {roll.offline && <Badge>OFFLINE</Badge>}
            </>
          }
        >
          <Button onClick={a.openExport}>Export…</Button>
          <Button variant="primary" className="px-3.5" onClick={a.openSelVariant}>
            Open {sel.scan.name} · {sel.variant.name} ↵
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
