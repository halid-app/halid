import { useEffect, useRef } from 'react';
import { runCommand, runRef, type CommandId } from '../../commands';
import type { RollEntry } from '../../backend/contract.gen';
import { showMoment, showSavedDay } from '../../domain/dates';
import { useBackendQuery } from '../../hooks/useBackendQuery';
import { sameVariant, type ScanInfo } from '../../domain/rolls';
import { magnificationText } from '../../domain/setups';
import { progressText } from '../../domain/states';
import { keyLabel } from '../../keys/describe';
import { cn } from '../../lib/cn';
import { useApp } from '../../store/app';
import { useData } from '../../store/data';
import { IDS } from '../../store/dom';
import { Badge, Button, ButtonKey, GroupHeading, SelectionMarker } from '../../ui';

const FLAT_BADGE = { flat: 'FLAT-FIELD', missing: 'FLAT-FIELD MISSING', none: 'NO FLAT-FIELD' } as const;

/** A card's buttons act on its scan: they select it, whichever of its variants was, then run the roll page's command. */
function onScan(sc: ScanInfo, run: () => void) {
  const { rowSel, setRowSel } = useApp.getState();
  if (rowSel?.scan !== sc.id && sc.variants[0]) setRowSel({ scan: sc.id, variant: sc.variants[0].id });
  run();
}

const scanCommand = (sc: ScanInfo, id: CommandId) => () => onScan(sc, () => void runRef(id));

/** A button for each of a scan's earlier settings, set aside by start over (FR-DATA-08): the dialog says what they are. */
function BringBackButtons({ sc }: { sc: ScanInfo }) {
  const scan = sc.id;
  const earlier = useBackendQuery(
    { type: 'earlierSettings', scan },
    (r) => (r.type === 'earlierSettings' ? r.earlier : undefined),
    () => [],
  );
  const saved = (earlier?.value ?? []).flatMap(({ name, settings }) =>
    settings.type === 'saved' ? [{ name, at: settings.saved }] : [],
  );
  // The day says which; the time too when two were set aside the same day.
  const day = (at: number | null) => (at === null ? null : showSavedDay(at));
  const label = ({ at }: { at: number | null }) => {
    if (at === null) return 'Bring back earlier settings…';
    const twice = saved.filter((o) => day(o.at) === day(at)).length > 1;
    return `Bring back settings from ${twice ? showMoment(at) : day(at)}…`;
  };
  return saved.map((s) => (
    <Button
      key={s.name}
      size="22"
      variant="ghost"
      data-component="EarlierSettings"
      onClick={() => onScan(sc, () => runCommand('roll.bringBack', { name: s.name }))}
    >
      {label(s)}
    </Button>
  ));
}

/** The roll's scans and their variants (FR-VER-01…03), with the pick marked. */
export function ScanList({ roll, scans }: { roll: RollEntry; scans: ScanInfo[] }) {
  const rowSel = useApp((s) => s.rowSel);
  const renaming = useApp((s) => s.renaming);
  const offline = useData((d) => d.offline);
  const unreadable = useData((d) => d.unreadable);
  const { setRowSel, setRenameText, commitRename } = useApp.getState();
  const open = () => runCommand('roll.openVariant');
  // Its only scan: removing it removes the roll, and the dialog asks as such.
  const removes = roll.scans.length < 2 ? 'Remove roll…' : 'Remove scan…';
  // The selected variant stays in sight as it moves; the page still opens at its top, on the strip.
  const list = useRef<HTMLDivElement>(null);
  const shown = useRef(rowSel);
  useEffect(() => {
    if (sameVariant(shown.current, rowSel)) return;
    shown.current = rowSel;
    list.current?.querySelector('[aria-current="true"]')?.scrollIntoView({ block: 'nearest' });
  }, [rowSel]);
  return (
    <div ref={list} data-component="ScanList" className="flex flex-col gap-3.5">
      <GroupHeading text="SCANS" />
      {scans.map((sc) => {
        const n = sc.frames.length;
        return (
          <div key={sc.id} data-component="ScanCard" className="flex flex-col pt-1">
            <div className="flex flex-wrap items-baseline gap-x-3 gap-y-1 px-3.5">
              <span className="font-semibold text-fg">{sc.name}</span>
              <span className="font-mono text-small text-fg-secondary">{sc.date}</span>
              <div className="flex-1" />
              {offline[sc.id] && <Badge>OFFLINE</Badge>}
              {unreadable[sc.id] && <Badge>UNREADABLE</Badge>}
              {sc.flat !== 'flat' && <Badge>{FLAT_BADGE[sc.flat]}</Badge>}
              <span className="font-mono text-small text-fg-tertiary">
                {sc.flat === 'flat' && 'flat-field · '}
                {n} frames
              </span>
            </div>
            {sc.setup && (
              <div className="px-3.5 pt-1 text-meta text-fg-tertiary">
                <span className="text-fg-soft">{sc.setup.name}</span>
                {' · '}
                {[sc.setup.lens, magnificationText(sc.setup.magnification), sc.setup.mirrored && 'mirrored']
                  .filter(Boolean)
                  .join(' · ')}
                {sc.removed && ' · its setup was removed from the library: the scan keeps its own copy'}
              </div>
            )}
            <div className="flex flex-wrap items-center gap-1 px-2 pt-1 pb-1.5">
              <Button size="22" variant="ghost" onClick={scanCommand(sc, 'roll.changeSetup')}>
                Change setup… <ButtonKey>{keyLabel('roll.changeSetup')}</ButtonKey>
              </Button>
              {sc.flat === 'missing' && (
                <Button size="22" variant="ghost" onClick={scanCommand(sc, 'roll.locateFlat')}>
                  Locate flat-field…
                </Button>
              )}
              <BringBackButtons sc={sc} />
              <Button size="22" variant="text" onClick={scanCommand(sc, 'roll.removeScan')}>
                {removes} <ButtonKey>{keyLabel('roll.removeScan')}</ButtonKey>
              </Button>
            </div>
            {sc.variants.map((v) => {
              const ref = { scan: sc.id, variant: v.id };
              const isPick = roll.pick?.scan === sc.id && roll.pick.variant === v.id;
              const selected = rowSel?.scan === sc.id && rowSel.variant === v.id;
              return (
                <div
                  key={v.id}
                  aria-current={selected || undefined}
                  onClick={() => setRowSel(ref)}
                  onDoubleClick={() => {
                    setRowSel(ref);
                    setTimeout(open, 0);
                  }}
                  className={cn(
                    'grid cursor-pointer grid-cols-[--spacing(3.5)_minmax(0,1fr)_--spacing(13)_auto] items-center gap-2.5 border-t border-line-subtle px-3.5 py-2 hover:bg-row-hover',
                    selected ? 'bg-row-selected' : 'bg-transparent',
                  )}
                >
                  <SelectionMarker on={selected} />
                  {renaming?.scan === sc.id && renaming.variant === v.id ? (
                    <input
                      id={IDS.renameInput}
                      data-component="InlineRename"
                      data-key-scope="rename"
                      aria-label="Variant name"
                      value={renaming.text}
                      onChange={(e) => setRenameText(e.target.value)}
                      onBlur={() => void commitRename()}
                      onClick={(e) => e.stopPropagation()}
                      className="h-6 w-full min-w-0 rounded-badge border border-accent bg-field px-1.5 text-body outline-none"
                    />
                  ) : (
                    <span className="truncate text-body">{v.name}</span>
                  )}
                  <span>
                    {isPick && (
                      <Badge tone="info" size="sm">
                        PICK
                      </Badge>
                    )}
                  </span>
                  <span className="text-right font-mono text-small text-fg-secondary tabular-nums">
                    {progressText(v.states, n)}
                  </span>
                </div>
              );
            })}
          </div>
        );
      })}
      <div className="flex flex-wrap gap-2">
        <Button onClick={() => runCommand('roll.newScan')}>
          New scan… <ButtonKey>{keyLabel('roll.newScan')}</ButtonKey>
        </Button>
        <Button onClick={() => runCommand('roll.newVariantFromAuto')}>
          New from auto <ButtonKey>{keyLabel('roll.newVariantFromAuto')}</ButtonKey>
        </Button>
        <Button onClick={() => runCommand('roll.newVariant')}>
          Duplicate <ButtonKey>{keyLabel('roll.newVariant')}</ButtonKey>
        </Button>
        <Button onClick={() => runCommand('roll.rename')}>
          Rename <ButtonKey>{keyLabel('roll.rename')}</ButtonKey>
        </Button>
        <Button onClick={() => runCommand('roll.setPick')}>
          Set as pick <ButtonKey>{keyLabel('roll.setPick')}</ButtonKey>
        </Button>
        <Button variant="quiet" onClick={() => runCommand('roll.deleteVariant')}>
          Delete variant… <ButtonKey>{keyLabel('roll.deleteVariant')}</ButtonKey>
        </Button>
      </div>
    </div>
  );
}
