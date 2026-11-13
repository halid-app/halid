import { Fragment, useState, type ReactNode } from 'react';
import { backend } from '../../backend';
import { runCommand } from '../../commands';
import type { FlatWarning, FolderListing } from '../../backend/contract.gen';
import { showDay, showTime, toIso } from '../../domain/dates';
import { flatWarningText, setupOption } from '../../domain/setups';
import { formatOptions } from '../../domain/formats';
import { useBackendQuery } from '../../hooks/useBackendQuery';
import { keyLabel } from '../../keys/describe';
import { cn } from '../../lib/cn';
import { baseName } from '../../lib/paths';
import { useApp } from '../../store/app';
import {
  chosenFlat,
  chosenMirrored,
  foundSettings,
  IMPORT_CHOICES,
  importFrameFiles,
  importFrames,
  importProgress,
  importRecipe,
  suggestedFlat,
  type FlatChoice,
  type ImportState,
} from '../../store/import';
import { preferences, useData } from '../../store/data';
import { errorText, stateProblemText } from '../../store/messages';
import {
  Badge,
  Button,
  CopyableText,
  Frame,
  ProgressBar,
  Segmented,
  SectionLabel,
  Select,
  TextField,
  FormGrid,
  FormLabel,
  RadioCards,
} from '../../ui';
import { DateRangeField } from '../roll/DateRangeField';
import { Notice } from './Notice';
import { StockPicker } from '../roll/StockPicker';
import { SuggestField } from '../roll/SuggestField';
import { cameras, lenses } from '../../domain/suggest';
import { recipeSteps } from '../../domain/recipes';
import { findScan } from '../../domain/rolls';

const Title = ({ children }: { children: ReactNode }) => <div className="text-title font-medium">{children}</div>;

/** "37 RAW · NEF · Nikon Z 6II". */
const filesText = (l: FolderListing) => {
  const kinds = [...new Set(l.files.map((f) => f.split('.').pop()?.toUpperCase() ?? ''))].filter(Boolean);
  return [`${l.files.length} RAW`, kinds.join(', '), l.camera].filter(Boolean).join(' · ');
};

/** "22 Sep 2026 · 14:02 – 15:40", or the two days when it spans more than one. */
const capturedText = ({ first, last }: NonNullable<FolderListing['captured']>) => {
  const [d1, t1] = showTime(first);
  const [d2, t2] = showTime(last);
  return d1 === d2 ? `${d1} · ${t1} – ${t2}` : `${d1} ${t1} – ${d2} ${t2}`;
};

export function FolderStep({ imp }: { imp: ImportState }) {
  const setups = useData((d) => d.setups);
  const l = imp.listing;
  const summary: [string, string][] = l
    ? [
        ['Files', filesText(l)],
        ...(l.captured ? [['Captured', capturedText(l.captured)] as [string, string]] : []),
        ...(l.flatField ? [['Looks like a flat-field', `${l.flatField} (even, no detail)`] as [string, string]] : []),
        ['Frames', String(importFrames(l, chosenFlat(imp, setups)))],
      ]
    : [];
  return (
    <div className="flex flex-col gap-[18px]">
      <Title>Choose a folder of RAW files</Title>
      <div className="flex gap-2.5">
        <div
          className={`flex h-[34px] flex-1 items-center rounded-control border border-line bg-field px-3 font-mono text-[12.5px] ${l ? 'text-fg' : 'text-fg-faint'}`}
        >
          {l ? <CopyableText>{l.path}</CopyableText> : 'No folder chosen'}
        </div>
        <Button className="h-[34px] px-3.5" onClick={() => runCommand('import.chooseFolder')}>
          {`${l ? 'Choose another folder…' : 'Choose folder…'}  ${keyLabel('import.chooseFolder')}`}
        </Button>
      </div>
      {l && (
        <div className="grid grid-cols-[160px_minmax(0,1fr)] gap-x-4 gap-y-2.5 rounded-control border border-line-card p-4 text-[12.5px]">
          {summary.map(([k, v]) => (
            <span key={k} className="contents">
              <span className="text-fg-tertiary">{k}</span>
              <span className="font-mono">{v}</span>
            </span>
          ))}
        </div>
      )}
      {l && <FolderSettingsChoice imp={imp} />}
      {l && <FolderContents listing={l} />}
    </div>
  );
}

/**
 * What the folder holds (FR-IMP-01): each file's own thumbnail, in frame
 * order, the negative as the camera saw it. It tells whether this is the
 * roll before anything is imported, on Windows too, whose folder picker
 * shows no files.
 */
function FolderContents({ listing }: { listing: FolderListing }) {
  const previews = backend().previews;
  return (
    <div data-component="FolderContents" className="grid grid-cols-8 gap-1.5 bg-film-base p-2">
      {listing.files.map((file) => (
        <div key={file} className="relative">
          <Frame picture={previews.listed(listing.path, file)} aspect={1.5} lazy title={file} className="w-auto" />
          {file === listing.flatField && (
            <Badge tone="solid" size="xs" className="absolute bottom-1 left-1">
              FLAT-FIELD
            </Badge>
          )}
        </div>
      ))}
    </div>
  );
}

/** A folder with a scan's settings: what each way of importing it does. */
const EXISTING = {
  keep: {
    title: 'Import with its settings',
    sub: 'The roll and its work come back as they were: every frame’s corrections and states, and its variants.',
  },
  startOver: {
    title: 'Start over',
    sub: 'Its settings are set aside in the folder as .halid.previous, nothing deleted, and the folder is imported as new.',
  },
} satisfies Record<ImportState['existing'], { title: string; sub: string }>;

/**
 * The settings the folder already has (FR-LIB-12): a scan's, to
 * import with them or start over; one the library has; or ones it can't
 * import as they are.
 */
function FolderSettingsChoice({ imp }: { imp: ImportState }) {
  const rolls = useData((d) => d.rolls);
  const found = foundSettings(imp.listing, rolls);
  const { impSet, openRoll } = useApp.getState();
  switch (found.kind) {
    case 'none':
      return null;
    case 'inLibrary':
      return (
        <div className="flex items-center gap-3">
          <Notice label="IN YOUR LIBRARY">
            This folder is already in your library, as {rolls[found.roll]?.name ?? found.brief.roll}.
          </Notice>
          <Button className="h-[34px] flex-none px-3.5" onClick={() => openRoll(found.roll)}>
            Go to its roll page
          </Button>
        </div>
      );
    case 'blocked':
      return <Notice label="CAN’T IMPORT">{stateProblemText(found.problem)}.</Notice>;
    case 'damaged':
      return (
        <Notice label="SETTINGS DAMAGED">
          {stateProblemText(found.problem)}. Importing starts it over: its settings are set aside in the folder as
          .halid.damaged, nothing deleted, and the folder is imported as new.
        </Notice>
      );
    case 'saved':
      return (
        <div className="flex flex-col gap-3.5" role="radiogroup" aria-label="This folder has Halid settings">
          <SectionLabel>
            HALID SETTINGS · {found.brief.roll?.toUpperCase()} · {found.brief.files} FRAMES
            {found.brief.scanned ? ` · SCANNED ${showDay(found.brief.scanned).toUpperCase()}` : ''}
          </SectionLabel>
          <RadioCards
            options={IMPORT_CHOICES.existing.map((value) => ({ value, ...EXISTING[value] }))}
            value={imp.existing}
            onChange={(existing) => impSet({ existing })}
          />
        </div>
      );
  }
}

/** What the folder is to the library. */
const MODES = {
  new: { title: 'New roll', sub: 'Start a new roll in the library from this folder.' },
  existing: {
    title: 'Add as a new scan of an existing roll',
    sub: 'For a re-scan with a better setup. The old scan and its variants stay.',
  },
} satisfies Record<ImportState['mode'], { title: string; sub: string }>;

export function RollStep({ imp }: { imp: ImportState }) {
  const order = useData((d) => d.order);
  const rolls = useData((d) => d.rolls);
  const impSet = useApp.getState().impSet;
  return (
    <div className="flex flex-col gap-3.5" role="radiogroup" aria-label="What is this folder?">
      <Title>What is this folder?</Title>
      <RadioCards
        options={IMPORT_CHOICES.mode.map((value) => ({ value, ...MODES[value] }))}
        value={imp.mode}
        onChange={(mode) => impSet({ mode })}
      />
      {imp.mode === 'existing' && (
        <div className="flex items-center gap-3 pl-11">
          <span className="text-[12.5px] text-fg-tertiary">Roll</span>
          <Select
            value={imp.target}
            onChange={(e) => impSet({ target: e.target.value })}
            className="h-[30px] min-w-[280px] px-2 text-body"
          >
            {order.map((id) => (
              <option key={id} value={id}>
                {rolls[id]?.name}
              </option>
            ))}
          </Select>
        </div>
      )}
    </div>
  );
}

/**
 * The recipe the roll starts with (FR-ADJ-06): the one last used with its
 * stock, until one is chosen. Only when the library has recipes.
 */
function RecipeChoice({ imp }: { imp: ImportState }) {
  const recipes = useData((d) => d.recipes);
  const name = useData((d) => importRecipe(imp, d));
  const convention = useData((d) => preferences(d).steps);
  const impSet = useApp.getState().impSet;
  if (!recipes.length) return null;
  const recipe = recipes.find((r) => r.name === name);
  return (
    <>
      <FormLabel>Recipe</FormLabel>
      <div className="flex min-w-0 items-center gap-3">
        <Select
          data-component="RecipeSelect"
          aria-label="Recipe"
          value={name ?? ''}
          onChange={(e) => impSet({ recipe: { name: e.target.value || null } })}
          className="h-8 min-w-[200px] px-2 text-[13px]"
        >
          <option value="">None</option>
          {recipes.map((r) => (
            <option key={r.name} value={r.name}>
              {r.name}
            </option>
          ))}
        </Select>
        <span className="truncate text-small text-fg-muted">
          {recipe
            ? `${recipeSteps(recipe, 'c41', convention)}${imp.recipe === 'stock' ? ' · last used with this stock' : ''}`
            : 'Optional · standing Lab steps under every frame’s own'}
        </span>
      </div>
    </>
  );
}

/** The name the backend will give the new roll (FR-LIB-06): the last it gave, while it works out another. */
function useSuggestedName(imp: ImportState) {
  const start = toIso(imp.from);
  const end = toIso(imp.to);
  const shot = { start: start ?? undefined, end: end ?? undefined };
  const name = useBackendQuery({ type: 'suggestRollName', stock: imp.stock, shot }, (r) =>
    r.type === 'rollName' ? r.name : undefined,
  );
  return name?.value ?? null;
}

export function MetadataStep({ imp }: { imp: ImportState }) {
  const order = useData((d) => d.order);
  const rolls = useData((d) => d.rolls);
  const impSet = useApp.getState().impSet;
  const isNew = imp.mode === 'new';
  const start = toIso(imp.from);
  const sameDay = start ? order.flatMap((id) => (rolls[id]?.shot.start === start ? [rolls[id]] : [])) : [];
  const suggested = useSuggestedName(imp);
  return (
    <div className="flex flex-col gap-4">
      <Title>{isNew ? 'About this roll' : 'About this scan'}</Title>
      <FormGrid>
        {isNew && (
          <>
            <FormLabel>Film stock</FormLabel>
            <StockPicker target="import" stock={imp.stock} maxHeight={300} />
            <FormLabel>Format</FormLabel>
            <Segmented
              size="lg"
              options={formatOptions()}
              value={imp.format}
              onChange={(format) => impSet({ format })}
              className="max-w-full flex-wrap justify-self-start"
              aria-label="Format"
            />
            <FormLabel>Shot</FormLabel>
            <DateRangeField
              target="import"
              from={imp.from}
              to={imp.to}
              onFrom={(from) => impSet({ from })}
              onTo={(to) => impSet({ to })}
            >
              <span className="text-small text-fg-muted">Optional</span>
            </DateRangeField>
            <FormLabel>Camera</FormLabel>
            <SuggestField
              field="imp.camera"
              value={imp.camera}
              onText={(camera) => impSet({ camera })}
              options={cameras(Object.values(rolls))}
              aria-label="Camera"
            />
            <FormLabel>Lens</FormLabel>
            <SuggestField
              field="imp.lens"
              value={imp.lens}
              onText={(lens) => impSet({ lens })}
              options={lenses(Object.values(rolls), imp.camera)}
              aria-label="Lens"
            />
          </>
        )}
        <RecipeChoice imp={imp} />
        <FormLabel>Scan date</FormLabel>
        <div className="flex items-center gap-3">
          <TextField
            mono
            value={imp.scanDate}
            onChange={(e) => impSet({ scanDate: e.target.value })}
            className="w-[140px]"
            aria-label="Scan date"
          />
          <span className="text-small text-fg-muted">From the files' capture time</span>
        </div>
      </FormGrid>
      {sameDay.length > 0 && (
        <Notice label="SAME DAY">
          {sameDay.map((r) => r.name).join(', ')} {sameDay.length > 1 ? 'were' : 'was'} also shot on {showDay(start)}.
          This roll will be named “{suggested}” — rename it any time.
        </Notice>
      )}
    </div>
  );
}

/** A flat-field as the backend checked it (FR-LENS-03): what's wrong with it, or why it can't be read. */
type FlatChecked = { warnings: FlatWarning[] } | { error: string };

/** The backend's check of a flat-field against the folder's frames (FR-LENS-03): none while it checks another. */
function useFlatCheck(flat: string | null, folder: string | undefined) {
  const check = useBackendQuery<FlatChecked>(
    flat && folder ? { type: 'checkFlat', flat, folder } : null,
    (r) => (r.type === 'flatChecked' ? { warnings: r.warnings } : undefined),
    (error) => ({ error: errorText(error) ?? '' }),
  );
  return check?.current ? check.value : null;
}

/**
 * Where the flat-field's picture has got to: what shows in its place, and
 * whether it sits on the film base, or in an outline when there's none.
 */
const FLAT_PICTURE = {
  none: { text: 'No flat-field', outline: true },
  unreadable: { text: 'Can’t be read', outline: true },
  reading: { text: 'Reading the flat-field…', outline: false },
  failed: { text: 'No picture', outline: false },
  shown: { text: null, outline: false },
} as const;

/**
 * The chosen flat-field's picture (FR-IMP-06): the light it recorded, as a
 * positive, so a frame of the roll or a picture shows before it's used. It
 * comes once the flat's check has, which keeps it for the backend to serve,
 * and it's always the chosen flat's: while another's loads, none shows.
 */
function FlatFieldPicture({ flat, check }: { flat: string | null; check: FlatChecked | null }) {
  const [loaded, setLoaded] = useState<{ flat: string; ok: boolean } | null>(null);
  const unreadable = !!check && 'error' in check;
  const picture = flat && check && !unreadable ? flat : null;
  const done = loaded && loaded.flat === picture ? loaded : null;
  const state: keyof typeof FLAT_PICTURE = !flat
    ? 'none'
    : unreadable
      ? 'unreadable'
      : !done
        ? 'reading'
        : done.ok
          ? 'shown'
          : 'failed';
  const { text, outline } = FLAT_PICTURE[state];
  return (
    <div
      data-component="FlatFieldPicture"
      data-state={state}
      className={`w-60 flex-none self-start border p-2 ${outline ? 'border-dashed border-line-sheet' : 'border-transparent bg-film-base'}`}
    >
      <div className="relative aspect-[1.5]">
        {picture && (
          <img
            key={picture}
            src={backend().previews.flat(picture).src}
            alt={`The flat-field ${baseName(picture)}`}
            onLoad={() => setLoaded({ flat: picture, ok: true })}
            onError={() => setLoaded({ flat: picture, ok: false })}
            className="absolute inset-0 size-full object-contain"
          />
        )}
        {text && <span className="absolute inset-0 grid place-items-center text-small text-fg-tertiary">{text}</span>}
      </div>
    </div>
  );
}

/**
 * The film's sides to the camera (FR-GEO-03), each with the frames as
 * they'll come out: as shot, or flipped back.
 */
const FILM_SIDES = [
  { value: false, title: 'Base side', sub: 'The shiny side · frames as shot' },
  { value: true, title: 'Emulsion side', sub: 'The matte side · frames flipped back' },
] as const;

/**
 * A frame of the roll as it will come out, flipped back or not: the one
 * in the middle, as the first is often the leader, blank or fogged.
 */
function FilmSidePicture({
  listing,
  flat,
  flipped,
}: {
  listing: FolderListing;
  flat: string | null;
  flipped: boolean;
}) {
  const files = importFrameFiles(listing, flat);
  const file = files[Math.floor(files.length / 2)];
  return (
    <div data-component="FilmSidePicture" data-flipped={flipped} className="bg-film-base p-1.5">
      {file && (
        <Frame
          picture={backend().previews.listed(listing.path, file)}
          aspect={1.5}
          title={file}
          className={cn('w-full', flipped && '-scale-x-100')}
        />
      )}
    </div>
  );
}

export function SetupStep({ imp }: { imp: ImportState }) {
  const setups = useData((d) => d.setups);
  const flats = useData((d) => d.flats);
  const { impSet, chooseFlatFile } = useApp.getState();
  const suggested = suggestedFlat(imp, setups);
  const flat = chosenFlat(imp, setups);
  const mirrored = chosenMirrored(imp, setups);
  const listing = imp.listing;
  const check = useFlatCheck(flat, imp.listing?.path);
  const problems = check ? ('error' in check ? [check.error] : check.warnings.map(flatWarningText)) : [];
  const flatCards: Record<FlatChoice, { title: string; sub?: string; titleClassName?: string }> = {
    suggested: {
      title: suggested ? baseName(suggested.path) : 'No flat-field found',
      titleClassName: 'font-mono',
      sub: !suggested
        ? 'None of the files looks like one'
        : suggested.from === 'folder'
          ? 'Detected as a flat-field · recommended'
          : `The flat-field of ${imp.setup.trim()}`,
    },
    file: {
      title: imp.flatFile ? baseName(imp.flatFile) : 'Choose another file…',
      titleClassName: imp.flatFile ? 'font-mono' : undefined,
      sub: imp.flatFile ? 'Chosen file · click again for another' : undefined,
    },
    none: { title: 'No flat-field', sub: 'Import without one' },
  };
  // The file: picks one, or picks the one already picked.
  const pick = (flat: FlatChoice) =>
    flat === 'file' && !(imp.flatFile && imp.flat !== 'file') ? void chooseFlatFile() : impSet({ flat });
  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-col gap-1.5">
        <Title>Scan setup</Title>
        {/* What a setup is, before its parts: it reads as only the flat-field otherwise (FR-IMP-06). */}
        <p data-part="setup-about" className="max-w-[640px] leading-[1.55] text-pretty text-fg-secondary">
          The rig you scan with: the light, the lens, and which side of the film faces the camera. Halid corrects every
          frame for it, flipping the frames the right way round, evening out the light with a flat-field and taking out
          the lens’s distortion. Set it up once, and the next roll starts from it.
        </p>
      </div>
      <FormGrid>
        <FormLabel>Setup</FormLabel>
        {setups.length ? (
          <div className="flex min-w-0 items-center gap-2">
            <Select
              data-component="SetupSelect"
              aria-label="Setup"
              value={imp.setup}
              onChange={(e) => impSet({ setup: e.target.value, mirrored: null })}
              className="h-8 min-w-0 flex-1 px-2 text-[13px]"
            >
              {setups.map((s) => (
                <option key={s.id} value={s.name}>
                  {setupOption(s, flats)}
                </option>
              ))}
            </Select>
            <Button size="32" onClick={() => runCommand('setups.import')}>
              Manage setups…
            </Button>
          </div>
        ) : (
          // The first import names the first setup.
          <TextField value={imp.setup} onChange={(e) => impSet({ setup: e.target.value })} aria-label="Setup" />
        )}
      </FormGrid>
      <div className="flex items-baseline gap-2.5 pt-1.5">
        <SectionLabel>FILM SIDE TO THE CAMERA</SectionLabel>
        <span className="text-small text-fg-tertiary">
          The frames come out as shown. {keyLabel('import.flipSide')} picks the other side.
        </span>
      </div>
      {listing && (
        <div className="grid max-w-[560px] grid-cols-2 gap-4" role="radiogroup" aria-label="Film side to the camera">
          <RadioCards
            options={FILM_SIDES.map((o) => ({
              ...o,
              picture: <FilmSidePicture listing={listing} flat={flat} flipped={o.value} />,
            }))}
            value={mirrored}
            onChange={(v) => impSet({ mirrored: v })}
          />
        </div>
      )}
      <div className="flex items-baseline gap-2.5 pt-1.5">
        <SectionLabel>FLAT-FIELD FRAME</SectionLabel>
        <span className="text-small text-fg-tertiary">
          Recommended. A shot of the empty light source evens out falloff.
        </span>
      </div>
      <div className="flex gap-4">
        <div className="flex min-w-0 flex-1 flex-col gap-4" role="radiogroup" aria-label="Flat-field frame">
          <RadioCards
            layout="inline"
            options={IMPORT_CHOICES.flat.map((value) => ({ value, ...flatCards[value] }))}
            value={imp.flat}
            onChange={pick}
          />
        </div>
        <FlatFieldPicture flat={flat} check={check} />
      </div>
      {problems.length > 0 && (
        <Notice label="CHECK THE FLAT">
          {problems.map((p) => (
            <span key={p} className="block">
              {p}
            </span>
          ))}
        </Notice>
      )}
      {(imp.flat === 'none' || (imp.flat === 'suggested' && !suggested)) && (
        <Notice label="NOTICE">
          Without a flat-field, edge falloff from the lens and light stays in the files, and auto levels ignore the
          frame edges. You can import now and add a flat later from the roll page.{' '}
          <button
            type="button"
            data-part="guide"
            onClick={() => runCommand('guide.open')}
            className="text-fg underline underline-offset-2 hover:text-accent focus-visible:focus-ring"
          >
            How to shoot one
          </button>
        </Notice>
      )}
    </div>
  );
}

/** A frame's number, from its ID ("f022" is frame 22). */
const frameNumber = (id: string) => Number(id.slice(1));

/** "1 to check · frame 22 has no clear edge" (FR-GEO-01). */
function checkText(check: readonly string[]) {
  if (!check.length) return '';
  const n = check.map(frameNumber).sort((a, b) => a - b);
  const which = n.length === 1 ? `frame ${n[0]} has` : `frames ${n.join(', ')} have`;
  return `${n.length} to check · ${which} no clear edge`;
}

/** The import's stages: reading, detecting and rendering. */
function ImportStages({
  read,
  detected,
  rendered,
  total,
  check,
}: Record<'read' | 'detected' | 'rendered' | 'total', number> & { check: readonly string[] }) {
  const stages: [string, number, string][] = [
    ['Reading RAW files', read, ''],
    ['Detecting frames', detected, checkText(check)],
    ['Rendering previews', rendered, ''],
  ];
  return (
    <div
      data-component="ImportStages"
      className="grid grid-cols-[170px_minmax(0,1fr)_56px] items-center gap-x-3.5 gap-y-2 text-[12.5px]"
    >
      {stages.map(([label, n, note]) => (
        <Fragment key={label}>
          <span className={n >= total ? 'text-fg-secondary' : 'text-fg'}>{label}</span>
          <div className="flex min-w-0 flex-col gap-[3px]">
            <div className="relative h-0.5 bg-line-card">
              <div
                className="absolute inset-y-0 left-0 bg-fg-secondary"
                style={{ width: `${total ? (n / total) * 100 : 0}%` }}
              />
            </div>
            {note && <span className="text-[11.5px] text-fg">{note}</span>}
          </div>
          <span className="text-right font-mono text-small text-fg-secondary tabular-nums">
            {n}/{total}
          </span>
        </Fragment>
      ))}
    </div>
  );
}

export function ProgressStep({ imp }: { imp: ImportState }) {
  const imports = useData((d) => d.imports);
  const { done, total, detected, rendered, check, failed, finished } = importProgress(imp, imports);
  const imported = imp.imported;
  const summary = useData((d) => findScan(d.rolls, imported?.scan)?.entry.summary);
  const variant = summary?.variants[0];
  const previews = backend().previews;
  return (
    <div className="flex flex-col gap-4">
      <div className="flex items-baseline gap-3.5">
        <Title>{finished ? 'Imported' : 'Importing'}</Title>
        <span className="font-mono text-[12.5px] text-fg-secondary tabular-nums">
          {done} / {total} frames
        </span>
      </div>
      <ProgressBar value={total ? done / total : 0} fill="bg-fg" />
      <ImportStages read={done} detected={detected} rendered={rendered} total={total} check={check} />
      {/* The camera's previews at once; the converted frames once the roll is analysed (FR-IMP-03, -04). */}
      <div className="grid grid-cols-6 gap-1.5 bg-film-base p-2">
        {Array.from({ length: total }, (_, i) => {
          const frame = summary?.frames[i];
          if (!imported || !frame || !variant)
            return <div key={i} className="aspect-[1.5] border border-dashed border-line-sheet" />;
          const ref = { scan: imported.scan, variant: variant.id, frame, index: i + 1 };
          return (
            <Frame
              key={frame}
              picture={finished ? previews.thumb(ref, variant.looks[i] ?? '') : previews.embedded(ref)}
              aspect={1.5}
              className="w-auto"
            />
          );
        })}
      </div>
      {failed.length > 0 && (
        <Notice label="COULDN’T READ">
          {failed.join(', ')} {failed.length > 1 ? 'aren’t' : 'isn’t'} readable as RAW, so{' '}
          {failed.length > 1 ? 'they stay' : 'it stays'} out of the roll’s analysis.
        </Notice>
      )}
    </div>
  );
}
