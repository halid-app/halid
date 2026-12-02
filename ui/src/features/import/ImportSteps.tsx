import { Fragment, useEffect, useState, type ReactNode } from 'react';
import { backend } from '../../backend';
import { runCommand } from '../../commands';
import type {
  ExposureRange,
  FlatChoice,
  FolderListing,
  FolderReading,
  FlatReport,
  Neighbour,
  Span,
} from '../../backend/contract.gen';
import { dayForm, showDay, showTime, toIso, unreadDay } from '../../domain/dates';
import { flatWarningText, setupLine, setupOption } from '../../domain/setups';
import { fmt, formatOptions } from '../../domain/formats';
import { useBackendQuery } from '../../hooks/useBackendQuery';
import { keyLabel } from '../../keys/describe';
import { cn } from '../../lib/cn';
import { baseName, parentOf } from '../../lib/paths';
import { useApp } from '../../store/app';
import {
  besideFolder,
  choiceOptions,
  IMPORT_CHOICES,
  importFormat,
  fastImport,
  importProgress,
  importRecipe,
  shownFlat,
  type ImportState,
} from '../../store/import';
import { preferences, useData, type ImportFolder } from '../../store/data';
import { errorText } from '../../store/messages';
import {
  Badge,
  Button,
  ButtonKey,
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
import { FolderSettingsNotice, StartOverNotice } from './FolderSettings';
import { Notice } from './Notice';
import { StockPicker } from '../roll/StockPicker';
import { SuggestField } from '../roll/SuggestField';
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

/** An exposure time as cameras show it: "1/250", "1/3", "0.4", "2". */
const shutter = (t: number) => {
  const per = 1 / t;
  return t < 1 && Math.abs(per - Math.round(per)) < 0.02 * per ? `1/${Math.round(per)}` : String(Number(t.toFixed(1)));
};

/** One value, or the least and most: "5.6", "5–7.1". */
const spanText = ({ least, most }: Span, show: (v: number) => string) =>
  show(least) === show(most) ? show(least) : `${show(least)}–${show(most)}`;

/** "1/500–1/200 s at f/5–7.1", with the ISO speeds when they differ (FR-IMP-10). */
const exposureText = ({ time, aperture, iso }: ExposureRange) => {
  const fNumber = (n: number) => String(Number(n.toFixed(1)));
  const shot = `${spanText(time, shutter)} s${aperture ? ` at f/${spanText(aperture, fNumber)}` : ''}`;
  return iso && iso.least !== iso.most ? `${shot}, ISO ${spanText(iso, String)}` : shot;
};

export function FolderStep({ imp }: { imp: ImportState }) {
  const folder = useData((d) => d.importFolder);
  const frames = useData((d) => d.importView?.frames.length ?? 0);
  const fast = useData((d) => fastImport(imp, d));
  const { reading, listing: l } = folder;
  const shown = reading?.path ?? l?.path;
  const summary: [string, string][] = l
    ? [
        ['Files', filesText(l)],
        ...(l.captured ? [['Captured', capturedText(l.captured)] as [string, string]] : []),
        ...(l.flatField ? [['Looks like a flat-field', `${l.flatField} (even, no detail)`] as [string, string]] : []),
        ['Frames', String(frames)],
      ]
    : [];
  return (
    <div className="flex flex-col gap-4.5">
      <Title>Choose a folder of RAW files</Title>
      <div className="flex gap-2.5">
        <div
          className={`relative flex h-8.5 flex-1 items-center gap-3 overflow-hidden rounded-control border border-line bg-field px-3 font-mono text-control ${shown ? 'text-fg' : 'text-fg-tertiary'}`}
        >
          <span className="min-w-0 flex-1 truncate">
            {shown ? <CopyableText>{shown}</CopyableText> : 'No folder chosen: choose one, or drop it on the window'}
          </span>
          {reading && <ReadingFolder reading={reading} />}
        </div>
        <Button className="h-8.5 px-3.5" onClick={() => runCommand('import.chooseFolder')}>
          {shown ? 'Choose another folder…' : 'Choose folder…'}
          <ButtonKey>{keyLabel('import.chooseFolder')}</ButtonKey>
        </Button>
      </div>
      <BesideFolders folder={folder} />
      {l && (
        // The folder summed up, dimmed while the next is read.
        <div className={cn('flex flex-col gap-4.5', reading && 'opacity-40')}>
          <div className="grid grid-cols-[--spacing(40)_minmax(0,1fr)] gap-x-4 gap-y-2.5 rounded-control border border-line-card p-4 text-control">
            {summary.map(([k, v]) => (
              <span key={k} className="contents">
                <span className="text-fg-tertiary">{k}</span>
                <span className="font-mono">{v}</span>
              </span>
            ))}
          </div>
          {l.settings && <FolderSettingsNotice settings={l.settings} />}
          {l.variedExposure && (
            <Notice label="EXPOSURE" tone="warn">
              This roll was scanned at different exposures, {exposureText(l.variedExposure)}, as when the camera chooses
              them. Halid follows each frame’s exposure, so it comes out as the film was exposed, but only to about a
              tenth of a stop. For the best result, scan in manual exposure, every frame at the same settings.
            </Notice>
          )}
          <FolderContents listing={l} />
          {/* Under the frames, which tell it's the roll: only its format is needed, and that is the last roll's. */}
          {fast && (
            <>
              <MetadataStep imp={imp} />
              <SetupLine />
            </>
          )}
        </div>
      )}
    </div>
  );
}

/** It takes no room of its own, so stepping through folders moves nothing on the page. */
function ReadingFolder({ reading }: { reading: FolderReading }) {
  return (
    <>
      <span data-component="FolderReading" className="flex-none font-sans text-fg-secondary tabular-nums">
        Reading {reading.read} of {reading.files} RAW files
      </span>
      <ProgressBar
        value={reading.files ? reading.read / reading.files : 0}
        className="absolute inset-x-0 bottom-0 h-0.5 bg-transparent"
      />
    </>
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
    <div data-component="BesideFolders" className="flex items-center gap-4 text-control">
      {side(besideFolder(folder, -1), 'import.previousFolder')}
      <span className="flex-none text-fg-tertiary tabular-nums">
        {at + 1} of {l.beside.length} in {baseName(parentOf(l.path))}
      </span>
      {side(besideFolder(folder, 1), 'import.nextFolder')}
    </div>
  );
}

/** It tells whether this is the roll before anything is imported, on Windows too, whose picker shows no files. */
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
  const view = useData((d) => d.importView);
  const offered = choiceOptions('mode', { order, importView: view });
  const impSet = useApp.getState().impSet;
  const none = { sub: 'There are no rolls in your library yet to add it to.', disabled: true };
  return (
    <div className="flex flex-col gap-3.5">
      <Title>What is this folder?</Title>
      <div
        className="flex flex-col gap-3.5"
        role="radiogroup"
        aria-label="What is this folder?"
        data-key-scope="importChoice"
        data-choice="mode"
      >
        <RadioCards
          keyed
          options={IMPORT_CHOICES.mode.map((value) => ({
            value,
            ...MODES[value],
            ...(offered.includes(value) ? {} : none),
          }))}
          value={imp.mode}
          onChange={(mode) => impSet({ mode })}
        />
      </div>
      {imp.mode === 'existing' && (
        <div className="flex items-center gap-3 pl-11">
          <span className="text-control text-fg-tertiary">Roll</span>
          <Select
            value={imp.target}
            onChange={(e) => impSet({ target: e.target.value })}
            className="h-7.5 min-w-70 px-2 text-body"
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

/** The recipe last used with the stock, until one is chosen (FR-ADJ-06). */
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
          className="h-8 min-w-50 px-2 text-body"
        >
          <option value="">None</option>
          {recipes.map((r) => (
            <option key={r.name} value={r.name}>
              {r.name}
            </option>
          ))}
        </Select>
        <span className="truncate text-small text-fg-tertiary">
          {recipe
            ? `${recipeSteps(recipe, 'c41', convention)}${imp.recipe === 'stock' ? ' · last used with this stock' : ''}`
            : 'Standing Lab steps under every frame’s own'}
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

/** A date typed that can't be read says so as it's typed, and how to type it; Continue waits for it. */
function DateHint({ typed, children }: { typed: readonly string[]; children: ReactNode }) {
  return typed.some(unreadDay) ? (
    <span data-part="date-unread" className="text-small text-fg">
      Can’t read it: type it as {dayForm()}
    </span>
  ) : (
    children
  );
}

/** Where the format came from, until one is chosen: a format nobody chose crops every frame (FR-LIB-04). */
function FormatFrom() {
  const from = useData((d) => {
    const id = d.importView?.formatFrom;
    return id ? (d.rolls[id]?.name ?? null) : null;
  });
  return (
    <span data-part="format-from" className="truncate text-small text-fg-secondary">
      {from ? `From your last roll, ${from}` : 'Not chosen yet: it sets every frame’s crop'}
    </span>
  );
}

export function MetadataStep({ imp }: { imp: ImportState }) {
  const order = useData((d) => d.order);
  const rolls = useData((d) => d.rolls);
  const format = useData((d) => importFormat(imp, d.importView));
  const impSet = useApp.getState().impSet;
  const isNew = imp.mode === 'new';
  const start = toIso(imp.from);
  const sameDay = start ? order.flatMap((id) => (rolls[id]?.shot.start === start ? [rolls[id]] : [])) : [];
  const suggested = useSuggestedName(imp);
  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-col gap-1.5">
        <Title>{isNew ? 'About this roll' : 'About this scan'}</Title>
        {isNew && (
          <p className="max-w-160 leading-[1.55] text-pretty text-fg-secondary">
            Only the format is needed now: it sets every frame’s crop. The rest can be left empty, and all of it can be
            changed on the roll page.
          </p>
        )}
      </div>
      <FormGrid>
        {isNew && (
          <>
            <FormLabel>Film stock</FormLabel>
            <StockPicker target="import" stock={imp.stock} maxHeight={300} />
            <FormLabel>Format</FormLabel>
            <div className="flex min-w-0 flex-wrap items-center gap-x-3 gap-y-1.5">
              <Segmented
                size="lg"
                options={formatOptions()}
                value={format}
                onChange={(format) => impSet({ format })}
                className="max-w-full flex-wrap"
                aria-label="Format"
              />
              {imp.format === null && <FormatFrom />}
            </div>
            <FormLabel>Shot</FormLabel>
            <DateRangeField
              target="import"
              from={imp.from}
              to={imp.to}
              onFrom={(from) => impSet({ from })}
              onTo={(to) => impSet({ to })}
            >
              <DateHint typed={[imp.from, imp.to]}>{null}</DateHint>
            </DateRangeField>
            <FormLabel>Film camera</FormLabel>
            <SuggestField
              field="imp.camera"
              value={imp.camera}
              onText={(camera) => impSet({ camera })}
              names={{ type: 'camera' }}
              aria-label="Film camera"
            />
            <FormLabel>Film lens</FormLabel>
            <SuggestField
              field="imp.lens"
              value={imp.lens}
              onText={(lens) => impSet({ lens })}
              names={{ type: 'lens', camera: imp.camera }}
              aria-label="Film lens"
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
            className="w-35"
            aria-label="Scan date"
          />
          <DateHint typed={[imp.scanDate]}>
            <span className="text-small text-fg-tertiary">From the files’ capture time</span>
          </DateHint>
        </div>
      </FormGrid>
      {sameDay.length > 0 && (
        <Notice label="SAME DAY" tone="info">
          {sameDay.map((r) => r.name).join(', ')} {sameDay.length > 1 ? 'were' : 'was'} also shot on {showDay(start)}.
          {suggested && <> This roll will be named “{suggested}”: rename it any time.</>}
        </Notice>
      )}
    </div>
  );
}

const FLAT_PICTURE = {
  none: { text: 'No flat-field', outline: true },
  unreadable: { text: 'Can’t be read', outline: true },
  reading: { text: 'Reading the flat-field…', outline: false },
  failed: { text: 'No picture', outline: false },
  shown: { text: null, outline: false },
} as const;

/** As a positive (FR-IMP-06), once the flat's check has kept it for the backend to serve; only ever the chosen flat's. */
function FlatFieldPicture({ flat, check }: { flat: string | null; check: FlatReport | null }) {
  const [loaded, setLoaded] = useState<{ flat: string; ok: boolean } | null>(null);
  const unreadable = check?.type === 'refused';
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

/** The film's side to the camera (FR-GEO-03). */
const FILM_SIDES = [
  { value: false, title: 'Base side', sub: 'The shiny side · frames as shot' },
  { value: true, title: 'Emulsion side', sub: 'The matte side · frames flipped back' },
] as const;

/** The frame in the middle, as the first is often the leader, blank or fogged. */
function FilmSidePicture({
  listing,
  frames,
  flipped,
}: {
  listing: FolderListing;
  /** The files the import makes frames of. */
  frames: readonly string[];
  flipped: boolean;
}) {
  const file = frames[Math.floor(frames.length / 2)];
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

/** The first setup's name (the library has none yet); empty, it shows what the core will call it. */
function SetupName({ name, unnamed }: { name: string; unnamed: string }) {
  const [typed, setTyped] = useState(name);
  const changeImport = useApp.getState().changeImport;
  return (
    <TextField
      value={typed}
      placeholder={unnamed}
      onChange={(e) => {
        setTyped(e.target.value);
        void changeImport({ setup: e.target.value });
      }}
      aria-label="Setup"
      className="placeholder:text-fg-tertiary"
    />
  );
}

/** What Start import does with a flat the check found fault with, and the ways out beside it (FR-IMP-06). */
function FlatCheck({ check, problems }: { check: FlatReport; problems: readonly string[] }) {
  return (
    <Notice
      label="CHECK THE FLAT"
      tone="warn"
      actions={
        <>
          <Button size="26" onClick={() => runCommand('import.chooseFlatFile')}>
            Choose another file…
          </Button>
          <Button size="26" onClick={() => runCommand('import.withoutFlat')}>
            Import without one
          </Button>
        </>
      }
    >
      {problems.map((p) => (
        <span key={p} className="block">
          {p}
        </span>
      ))}
      <span className="block text-fg">
        {check.type === 'refused'
          ? 'Start import keeps it in the setup, and the frames render without it while it can’t be read.'
          : 'Start import uses it as it is: every frame is corrected with this flat, problems and all.'}
      </span>
    </Notice>
  );
}

/** The flat-field's problems, as the shell's check of it against the folder found them (FR-LENS-03). */
function useFlatCheck() {
  const listing = useData((d) => d.importFolder.listing);
  const flat = useData((d) => d.importView?.flat ?? null);
  const check = useData((d) => d.importView?.check ?? null);
  const checkImportFlat = useApp.getState().checkImportFlat;
  // Asked once for each flat-field and folder, from whichever step shows it first.
  useEffect(() => {
    if (flat && listing && !check) void checkImportFlat();
  }, [flat, listing, check, checkImportFlat]);
  const problems = !check
    ? []
    : check.type === 'refused'
      ? [errorText(check.error) ?? '']
      : check.warnings.map(flatWarningText);
  return { check, problems };
}

/** A repeat roll's setup on one line (FR-IMP-11): the setup step, a key away, changes it. */
function SetupLine() {
  const view = useData((d) => d.importView);
  const { check, problems } = useFlatCheck();
  if (!view?.copy) return null;
  return (
    <div data-part="setup-line" className="flex flex-col gap-2.5">
      <div className="flex items-baseline gap-2.5">
        <SectionLabel>SCAN SETUP</SectionLabel>
        <span className="text-small text-fg-tertiary">What every frame is corrected with.</span>
      </div>
      <div className="flex min-w-0 items-center gap-3 rounded-control border border-line px-4 py-2.5">
        <span className="flex min-w-0 flex-1 flex-col gap-0.5">
          <span className="truncate text-body">{view.setup}</span>
          <span className="truncate text-small text-fg-tertiary">{setupLine(view.copy)}</span>
        </span>
        <Button onClick={() => runCommand('import.changeSetup')}>
          Change…
          <ButtonKey>{keyLabel('import.changeSetup')}</ButtonKey>
        </Button>
      </div>
      {check && problems.length > 0 && <FlatCheck check={check} problems={problems} />}
    </div>
  );
}

export function SetupStep({ imp }: { imp: ImportState }) {
  const setups = useData((d) => d.setups);
  const flats = useData((d) => d.flats);
  const listing = useData((d) => d.importFolder.listing);
  const view = useData((d) => d.importView);
  const order = useData((d) => d.order);
  const flatsOffered = choiceOptions('flat', { order, importView: view });
  const { changeImport, chooseFlatFile } = useApp.getState();
  const suggested = view?.suggested ?? null;
  const flat = view?.flat ?? null;
  const chosen = view?.chosen;
  const { check, problems } = useFlatCheck();
  // Offered only when one is found: else "none" says so, as the one card that means it.
  const flatCards: Record<FlatChoice, { title: string; sub?: string; titleClassName?: string }> = {
    suggested: {
      title: suggested ? baseName(suggested.path) : '',
      titleClassName: 'font-mono',
      sub:
        suggested?.from === 'folder'
          ? 'Detected as a flat-field · recommended'
          : `The flat-field of ${view?.setup.trim()}`,
    },
    file: {
      title: chosen?.flatFile ? baseName(chosen.flatFile) : 'Choose another file…',
      titleClassName: chosen?.flatFile ? 'font-mono' : undefined,
      sub: chosen?.flatFile ? 'Chosen file · select it again for another' : undefined,
    },
    none: { title: 'No flat-field', sub: suggested ? 'Import without one' : 'None of the files looks like one' },
  };
  // The file: picks one, or picks the one already picked.
  const pick = (flat: FlatChoice) =>
    void (flat === 'file' && !(chosen?.flatFile && chosen.flat !== 'file') ? chooseFlatFile() : changeImport({ flat }));
  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-col gap-1.5">
        <Title>Scan setup</Title>
        {/* What a setup is, before its parts: it reads as only the flat-field otherwise (FR-IMP-06). */}
        <p data-part="setup-about" className="max-w-160 leading-[1.55] text-pretty text-fg-secondary">
          The rig you scan with: the light, the lens, and which side of the film faces the camera. Halid corrects every
          frame for it, flipping the frames the right way round, evening out the light with a flat-field and taking out
          the lens’s distortion. Set it up once, and the next roll starts from it.
        </p>
      </div>
      <FormGrid>
        <FormLabel>Setup</FormLabel>
        {setups.length > 1 ? (
          <div className="flex min-w-0 items-center gap-2">
            <Select
              data-component="SetupSelect"
              aria-label="Setup"
              value={view?.setup ?? ''}
              onChange={(e) => void changeImport({ setup: e.target.value })}
              className="h-8 min-w-0 flex-1 px-2 text-body"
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
        ) : setups.length ? (
          // One setup: nothing to choose from, but another can be made.
          <div className="flex min-w-0 items-center gap-3">
            <span data-part="setup-name" className="min-w-0 truncate text-body">
              {view?.setup}
            </span>
            <Button size="32" onClick={() => runCommand('setups.import')}>
              Change…
            </Button>
          </div>
        ) : (
          // The first import names the first setup.
          <SetupName name={view?.setup ?? ''} unnamed={view?.newName ?? ''} />
        )}
        {/* The rig the frames are corrected with, so a wrong setup is seen before they render (FR-IMP-06). */}
        {view?.copy && (
          <span data-part="setup-summary" className="col-start-2 -mt-2 truncate text-small text-fg-tertiary">
            {setupLine(view.copy)}
          </span>
        )}
      </FormGrid>
      <div className="flex items-baseline gap-2.5 pt-1.5">
        <SectionLabel>FILM SIDE TO THE CAMERA</SectionLabel>
        <span className="text-small text-fg-tertiary">The frames come out as shown.</span>
      </div>
      {listing && (
        <div
          className="grid max-w-140 grid-cols-2 gap-4"
          role="radiogroup"
          aria-label="Film side to the camera"
          data-key-scope="importChoice"
          data-choice="side"
        >
          <RadioCards
            keyed
            options={FILM_SIDES.map((o) => ({
              ...o,
              picture: <FilmSidePicture listing={listing} frames={view?.frames ?? []} flipped={o.value} />,
            }))}
            value={view?.mirrored ?? false}
            onChange={(v) => void changeImport({ mirrored: v })}
          />
        </div>
      )}
      <div className="flex items-baseline gap-2.5 pt-1.5">
        <SectionLabel>FLAT-FIELD FRAME</SectionLabel>
        <span className="text-small text-fg-tertiary">
          Recommended: a shot of just the light, which evens out the corners of every frame.
        </span>
      </div>
      <div className="flex gap-4">
        <div
          className="flex min-w-0 flex-1 flex-col gap-4"
          role="radiogroup"
          aria-label="Flat-field frame"
          data-key-scope="importChoice"
          data-choice="flat"
        >
          <RadioCards
            keyed
            layout="inline"
            options={flatsOffered.map((value) => ({ value, ...flatCards[value] }))}
            value={shownFlat(view)}
            onChange={pick}
          />
        </div>
        <FlatFieldPicture flat={flat} check={check} />
      </div>
      <StartOverNotice imp={imp} />
      {check && problems.length > 0 && <FlatCheck check={check} problems={problems} />}
      {!flat && chosen?.flat !== 'file' && (
        <Notice label="NO FLAT-FIELD" tone="info">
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

/** What Start import makes, said before the one step that writes beside the RAW files. */
export function ImportSummary({ imp }: { imp: ImportState }) {
  const frames = useData((d) => d.importView?.frames.length ?? 0);
  const format = useData((d) => importFormat(imp, d.importView));
  const target = useData((d) => d.rolls[imp.target]?.name ?? '');
  const name = useSuggestedName(imp);
  const as =
    imp.mode === 'new' ? `a new roll${name ? `, “${name}”` : ''}, ${fmt(format).label}` : `a new scan of “${target}”`;
  return (
    <p data-part="import-summary" className="text-small leading-normal text-pretty text-fg-secondary">
      <span className="text-fg">
        Imports {frames} {frames === 1 ? 'frame' : 'frames'} as {as}.
      </span>{' '}
      Your RAW files aren’t changed: Halid keeps its work in a hidden .halid folder beside them.
    </p>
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
      className="grid grid-cols-[--spacing(42.5)_minmax(0,1fr)_--spacing(14)] items-center gap-x-3.5 gap-y-2 text-control"
    >
      {stages.map(([label, n, note]) => (
        <Fragment key={label}>
          <span className={n >= total ? 'text-fg-secondary' : 'text-fg'}>{label}</span>
          <div className="flex min-w-0 flex-col gap-0.75">
            <div className="relative h-0.5 bg-line-card">
              <div
                className="absolute inset-y-0 left-0 bg-fg-secondary"
                style={{ width: `${total ? (n / total) * 100 : 0}%` }}
              />
            </div>
            {note && <span className="text-meta text-fg">{note}</span>}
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
  // Done once every frame is read (FR-IMP-04): the rest goes on as the roll is used.
  const going = finished && (detected < total || rendered < total);
  return (
    <div className="flex flex-col gap-4">
      <div className="flex items-baseline gap-3.5">
        <Title>{finished ? 'Imported' : 'Importing'}</Title>
        {going && (
          <span className="text-control text-fg-secondary">
            Open the roll now: frames are found and rendered as you go.
          </span>
        )}
      </div>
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
        <Notice label="COULDN’T READ" tone="warn">
          {failed.join(', ')} {failed.length > 1 ? 'aren’t' : 'isn’t'} readable as RAW, so{' '}
          {failed.length > 1 ? 'they stay' : 'it stays'} out of the roll’s analysis.
        </Notice>
      )}
    </div>
  );
}
