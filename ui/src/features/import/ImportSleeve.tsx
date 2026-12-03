import { useState, type ReactNode } from 'react';
import { backend } from '../../backend';
import type { Neighbour } from '../../backend/contract.gen';
import { runCommand } from '../../commands';
import { fmt } from '../../domain/formats';
import { sleeveRows } from '../../domain/libraryLayout';
import { findScan } from '../../domain/rolls';
import { keyLabel } from '../../keys/describe';
import { cn } from '../../lib/cn';
import { baseName, parentOf } from '../../lib/paths';
import { useInnerSize } from '../../lib/size';
import { useData, type ImportFolder } from '../../store/data';
import { besideFolder, importFormat, importProgress, type ImportState } from '../../store/import';
import { ButtonKey, EmptyStrip, Frame, KeyCap, SprocketBand } from '../../ui';

interface Slot {
  key: string;
  /** Null: not imported yet, an empty place in the strip. */
  picture: ReactNode;
  /** The edge print under it: its number, or what it is. */
  edge: string;
  /** Beside the number, as the roll page writes a frame's state. */
  mark?: string;
}

/** In px: the sleeve's own padding, a strip's sides, the gaps, the edge print and a sprocket band. */
const PAD = 24;
const SIDE = 6;
const GAP = 5;
const ROW_GAP = 10;
const EDGE = 16;
const PERFS = 9;
/** Smaller than this, the sleeve scrolls instead (960×500). */
const MIN_FRAME_HEIGHT = 52;
/** A camera's capture, film and holder: the frames shown are captures, whatever the format. */
const CAPTURE = 1.5;

/** The roll beside every step of its import: its frames as a sleeve, numbered in the edge print (FR-IMP-01). */
export function ImportSleeve({ imp }: { imp: ImportState }) {
  const folder = useData((d) => d.importFolder);
  const view = useData((d) => d.importView);
  const format = useData((d) =>
    imp.mode === 'existing' && d.rolls[imp.target] ? d.rolls[imp.target].format : importFormat(imp, d.importView),
  );
  const imports = useData((d) => d.imports);
  const summary = useData((d) => findScan(d.rolls, imp.imported?.scan)?.entry.summary);
  const { listing, reading } = folder;
  const progress = imp.step === 'progress';

  let slots: Slot[] = [];
  if (progress) {
    const { total, check, finished } = importProgress(imp, imports);
    const variant = summary?.variants[0];
    const previews = backend().previews;
    slots = Array.from({ length: total }, (_, i) => {
      const frame = summary?.frames[i];
      const ref =
        imp.imported && frame && variant ? { scan: imp.imported.scan, variant: variant.id, frame, index: i + 1 } : null;
      return {
        key: frame ?? String(i),
        // The camera's previews at once; the converted frames once the roll is analysed (FR-IMP-03, -04).
        picture: ref && variant && (
          <Frame
            picture={finished ? previews.thumb(ref, variant.looks[i] ?? '') : previews.embedded(ref)}
            aspect={CAPTURE}
            // The camera's are as captured; the converted frames come turned (FR-GEO-12).
            className={cn('w-full', !finished && imp.upsideDown && 'rotate-180')}
          />
        ),
        edge: String(i + 1),
        mark: frame && check.includes(frame) ? 'CHECK' : undefined,
      };
    });
  } else if (listing) {
    // The files the import makes frames of, numbered; the one left out is its flat-field.
    const frames = view?.frames ?? listing.files;
    slots = listing.files.map((file) => {
      const n = frames.indexOf(file);
      return {
        key: file,
        picture: (
          <Frame
            picture={backend().previews.listed(listing.path, file)}
            aspect={CAPTURE}
            lazy
            title={file}
            // As the frames will come out: flipped back when the emulsion side faced the camera (FR-GEO-03), turned when upside down (FR-GEO-12).
            className={cn('w-full', view?.mirrored && '-scale-x-100', imp.upsideDown && 'rotate-180')}
          />
        ),
        edge: n < 0 ? 'FLAT-FIELD' : String(n + 1),
      };
    });
  }

  return (
    <div data-component="ImportSleeve" className="flex min-w-0 flex-1 flex-col">
      {imp.step === 'folder' && <BesideFolders folder={folder} />}
      {slots.length ? (
        <Sleeve
          slots={slots}
          format={fmt(format)}
          component={progress ? 'ImportedFrames' : 'FolderContents'}
          dim={!progress && !!reading}
        />
      ) : (
        <NoRoll reading={!!reading} />
      )}
    </div>
  );
}

function Sleeve({
  slots,
  format: F,
  component,
  dim,
}: {
  slots: Slot[];
  format: ReturnType<typeof fmt>;
  component: string;
  /** While the next folder is read. */
  dim: boolean;
}) {
  const [area, setArea] = useState<HTMLDivElement | null>(null);
  const { width: W, height: H } = useInnerSize(area);
  const rows = sleeveRows(slots, F.per);
  const n = rows.length;
  // The whole roll at once where the room allows, as on a contact sheet.
  const over = (F.sp ? 2 * PERFS : SIDE) + EDGE;
  const fh = Math.max(MIN_FRAME_HEIGHT, (H - 2 * PAD - (n - 1) * ROW_GAP - n * over) / n);
  const width = Math.min(W - 2 * PAD, fh * CAPTURE * F.per + (F.per - 1) * GAP + 2 * SIDE);
  const pitch = (width - 2 * SIDE + GAP) / F.per / 8;
  const perfs = <SprocketBand pitch={pitch} height={PERFS} holeHeight={4} />;
  return (
    // Not a Tab stop (Chromium makes a scroller one): it only shows the roll.
    <div ref={setArea} tabIndex={-1} className="flex min-h-0 flex-1 overflow-auto" style={{ padding: PAD }}>
      <div className={cn('m-auto flex-none', dim && 'opacity-40')} style={{ width }}>
        <div data-component={component} className="flex flex-col" style={{ gap: ROW_GAP }}>
          {rows.map((row, r) => (
            <div key={r} className="bg-film-base" style={{ padding: `0 ${SIDE}px` }}>
              {F.sp ? perfs : <div style={{ height: SIDE }} />}
              <div className="flex" style={{ gap: GAP }}>
                {row.frames.map(({ f }) => (
                  <div key={f.key} className="min-w-0 flex-1">
                    {f.picture ?? (
                      <div className="border border-dashed border-line-sheet" style={{ aspectRatio: CAPTURE }} />
                    )}
                  </div>
                ))}
                {Array.from({ length: row.pads }, (_, z) => (
                  <div key={`pad${z}`} className="flex-1" />
                ))}
              </div>
              {F.sp && perfs}
              <div className="flex items-center" style={{ gap: GAP, height: EDGE }}>
                {row.frames.map(({ f }) => (
                  <span
                    key={f.key}
                    data-part="edge"
                    className="flex min-w-0 flex-1 gap-2 font-mono text-badge font-medium tracking-[.08em] text-edge"
                  >
                    <span className="truncate">{f.edge}</span>
                    {f.mark && <span className="flex-none text-fg">{f.mark}</span>}
                  </span>
                ))}
                {Array.from({ length: row.pads }, (_, z) => (
                  <span key={`pad${z}`} className="flex-1" />
                ))}
              </div>
            </div>
          ))}
        </div>
      </div>
    </div>
  );
}

/** Nothing loaded yet: where the roll will go, and how it gets there. */
function NoRoll({ reading }: { reading: boolean }) {
  return (
    <div className="flex min-h-0 flex-1 flex-col items-center justify-center-safe gap-5 overflow-auto p-10">
      <EmptyStrip className={cn('w-105 max-w-full', reading && 'opacity-40')} />
      {!reading && (
        <div className="flex flex-col items-center gap-1.5 text-center">
          <span className="text-subheading font-medium">Drop a roll’s folder here</span>
          <span className="flex items-center gap-1.5 text-small text-fg-secondary">
            A folder of RAW files, one frame each, or choose one with
            <KeyCap>{keyLabel('import.chooseFolder')}</KeyCap>
          </span>
        </div>
      )}
    </div>
  );
}

/** The folders beside this one (FR-IMP-01), stepped through as one goes through a box of rolls. */
function BesideFolders({ folder }: { folder: ImportFolder }) {
  const l = folder.listing;
  if (!l || l.beside.length < 2) return null;
  const at = l.beside.findIndex((f) => f.path === (folder.reading?.path ?? l.path));
  if (at < 0) return null;
  const side = (f: Neighbour | null, command: 'import.previousFolder' | 'import.nextFolder') => (
    <button
      type="button"
      disabled={!f}
      title={f ? `${f.path} · ${f.files} RAW` : undefined}
      onClick={() => runCommand(command)}
      className={cn(
        'min-w-0 flex-1 truncate font-mono text-fg-secondary hover:text-fg focus-visible:focus-ring disabled:invisible',
        command === 'import.nextFolder' ? 'text-right' : 'text-left',
      )}
    >
      {f &&
        (command === 'import.previousFolder' ? (
          <>
            <ButtonKey className="mr-2">{keyLabel(command)}</ButtonKey>
            {baseName(f.path)}
          </>
        ) : (
          <>
            {baseName(f.path)}
            <ButtonKey className="ml-2">{keyLabel(command)}</ButtonKey>
          </>
        ))}
    </button>
  );
  return (
    <div
      data-component="BesideFolders"
      className="flex h-10 flex-none items-center gap-4 border-b border-line-subtle px-6 text-control"
    >
      {side(besideFolder(folder, -1), 'import.previousFolder')}
      <span className="flex-none text-fg-tertiary tabular-nums">
        {at + 1} of {l.beside.length} in {baseName(parentOf(l.path))}
      </span>
      {side(besideFolder(folder, 1), 'import.nextFolder')}
    </div>
  );
}
