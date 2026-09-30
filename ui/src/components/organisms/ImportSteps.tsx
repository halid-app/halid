import type { ReactNode } from 'react';
import { FORMAT_KEYS, FORMATS } from '../../domain/formats';
import { shortStock } from '../../domain/stocks';
import { look, photoUrl } from '../../mock/preview';
import { makeFrames, MOCK_FOLDER, type ImportState } from '../../mock/seed';
import { useApp } from '../../store/app';
import { Button, Frame, ProgressBar, Segmented, SectionLabel, Select, TextField } from '../atoms';
import { DateRangeField, Notice, RadioCard, StockPicker } from '../molecules';
import { FormGrid, FormLabel } from './RollMetadataForm';

const Title = ({ children }: { children: ReactNode }) => <div className="text-title font-medium">{children}</div>;
const FORMAT_OPTIONS = FORMAT_KEYS.map((k) => ({ value: k, label: FORMATS[k].short }));

export function FolderStep({ imp }: { imp: ImportState }) {
  const impSet = useApp.getState().impSet;
  const summary: [string, string][] = [
    ['Files', MOCK_FOLDER.files],
    ['Captured', MOCK_FOLDER.captured],
    ['Looks like a flat-field', MOCK_FOLDER.flatNote],
    ['Frames', MOCK_FOLDER.frames],
  ];
  return (
    <div className="flex flex-col gap-[18px]">
      <Title>Choose a folder of RAW files</Title>
      <div className="flex gap-2.5">
        <div
          className={`flex h-[34px] flex-1 items-center rounded-control border border-line bg-field px-3 font-mono text-[12.5px] ${imp.folder ? 'text-fg' : 'text-fg-faint'}`}
        >
          {imp.folder ?? 'No folder chosen'}
        </div>
        <Button className="h-[34px] px-3.5" onClick={() => impSet({ folder: MOCK_FOLDER.path })}>
          Choose folder…
        </Button>
      </div>
      {imp.folder && (
        <div className="grid grid-cols-[160px_minmax(0,1fr)] gap-x-4 gap-y-2.5 rounded-control border border-line-card p-4 text-[12.5px]">
          {summary.map(([k, v]) => (
            <span key={k} className="contents">
              <span className="text-fg-tertiary">{k}</span>
              <span className="font-mono">{v}</span>
            </span>
          ))}
        </div>
      )}
    </div>
  );
}

export function RollStep({ imp }: { imp: ImportState }) {
  const rolls = useApp((s) => s.rolls);
  const impSet = useApp.getState().impSet;
  return (
    <div className="flex flex-col gap-3.5" role="radiogroup" aria-label="What is this folder?">
      <Title>What is this folder?</Title>
      <RadioCard
        selected={imp.mode === 'new'}
        onSelect={() => impSet({ mode: 'new' })}
        title="New roll"
        sub="Start a new roll in the library from this folder."
      />
      <RadioCard
        selected={imp.mode === 'existing'}
        onSelect={() => impSet({ mode: 'existing' })}
        title="Add as a new scan of an existing roll"
        sub="For a re-scan with a better setup. The old scan and its variants stay."
      />
      {imp.mode === 'existing' && (
        <div className="flex items-center gap-3 pl-11">
          <span className="text-[12.5px] text-fg-tertiary">Roll</span>
          <Select
            value={imp.target}
            onChange={(e) => impSet({ target: e.target.value })}
            className="h-[30px] min-w-[280px] px-2 text-body"
          >
            {rolls.map((r) => (
              <option key={r.id} value={r.id}>
                {r.name}
              </option>
            ))}
          </Select>
        </div>
      )}
    </div>
  );
}

export function MetadataStep({ imp }: { imp: ImportState }) {
  const rolls = useApp((s) => s.rolls);
  const impSet = useApp.getState().impSet;
  const isNew = imp.mode === 'new';
  const sameDay = rolls.filter((r) => r.from && r.from === imp.from);
  return (
    <div className="flex flex-col gap-4">
      <Title>{isNew ? 'About this roll' : 'About this scan'}</Title>
      <FormGrid>
        {isNew && (
          <>
            <FormLabel>Film stock</FormLabel>
            <StockPicker target="import" stock={imp.stock} process={imp.process} iso={imp.iso} maxHeight={300} />
            <FormLabel>Format</FormLabel>
            <Segmented
              size="lg"
              options={FORMAT_OPTIONS}
              value={imp.format}
              onChange={(format) => impSet({ format })}
              className="max-w-full flex-wrap justify-self-start"
              aria-label="Format"
            />
            <FormLabel>Shot</FormLabel>
            <DateRangeField
              target="imp"
              from={imp.from}
              to={imp.to}
              onFrom={(from) => impSet({ from })}
              onTo={(to) => impSet({ to })}
            >
              <span className="text-small text-fg-muted">Optional</span>
            </DateRangeField>
            <FormLabel>Camera</FormLabel>
            <TextField value={imp.camera} onChange={(e) => impSet({ camera: e.target.value })} />
            <FormLabel>Lens</FormLabel>
            <TextField value={imp.lens} onChange={(e) => impSet({ lens: e.target.value })} />
          </>
        )}
        <FormLabel>Scan date</FormLabel>
        <div className="flex items-center gap-3">
          <TextField mono defaultValue={MOCK_FOLDER.scanDate} className="w-[140px]" aria-label="Scan date" />
          <span className="text-small text-fg-muted">From the files' capture time</span>
        </div>
      </FormGrid>
      {sameDay.length > 0 && (
        <Notice label="SAME DAY">
          {sameDay.map((r) => r.name).join(', ')} {sameDay.length > 1 ? 'were' : 'was'} also shot on {imp.from}. This
          roll will be named “{shortStock(imp.stock)} · {imp.from} · {sameDay.length + 1}” — rename it any time.
        </Notice>
      )}
    </div>
  );
}

export function SetupStep({ imp }: { imp: ImportState }) {
  const impSet = useApp.getState().impSet;
  return (
    <div className="flex flex-col gap-4">
      <Title>Scan setup</Title>
      <FormGrid>
        <FormLabel>Setup</FormLabel>
        <TextField value={imp.setup} onChange={(e) => impSet({ setup: e.target.value })} />
      </FormGrid>
      <div className="flex items-baseline gap-2.5 pt-1.5">
        <SectionLabel>FLAT-FIELD FRAME</SectionLabel>
        <span className="text-small text-fg-tertiary">
          Recommended. A shot of the empty light source evens out falloff.
        </span>
      </div>
      <div className="flex flex-col gap-4" role="radiogroup" aria-label="Flat-field frame">
        <RadioCard
          layout="inline"
          selected={imp.flat === 'auto'}
          onSelect={() => impSet({ flat: 'auto' })}
          title={MOCK_FOLDER.flatFile}
          titleClassName="font-mono"
          sub="Detected as a flat-field · recommended"
        />
        <RadioCard
          layout="inline"
          selected={imp.flat === 'pick'}
          onSelect={() => impSet({ flat: 'pick' })}
          title="Choose another file…"
        />
        <RadioCard
          layout="inline"
          selected={imp.flat === 'none'}
          onSelect={() => impSet({ flat: 'none' })}
          title="No flat-field"
          sub="Import without one"
        />
      </div>
      {imp.flat === 'none' && (
        <Notice label="NOTICE">
          Without a flat-field, edge falloff from the lens and light stays in the files, and auto levels ignore the
          frame edges. You can import now and add a flat later from the roll page.
        </Notice>
      )}
    </div>
  );
}

const IMPORT_PREVIEW = { id: 'ek', format: '35mm' as const, bw: false };
const previewFrames = makeFrames('ek', MOCK_FOLDER.frameCount, false);

export function ProgressStep({ imp }: { imp: ImportState }) {
  const total = MOCK_FOLDER.frameCount;
  const done = imp.progress >= total;
  return (
    <div className="flex flex-col gap-4">
      <div className="flex items-baseline gap-3.5">
        <Title>{done ? 'Imported' : 'Importing'}</Title>
        <span className="font-mono text-[12.5px] text-fg-secondary tabular-nums">
          {imp.progress} / {total} frames
        </span>
      </div>
      <ProgressBar value={imp.progress / total} fill="bg-fg" />
      <div className="grid grid-cols-6 gap-1.5 bg-film-base p-2">
        {previewFrames.slice(0, imp.progress).map((f) => (
          <Frame
            key={f.n}
            src={photoUrl(IMPORT_PREVIEW, f)}
            look={look(IMPORT_PREVIEW, f)}
            aspect={1.5}
            className="w-auto"
          />
        ))}
        {Array.from({ length: total - imp.progress }, (_, i) => (
          <div key={i} className="aspect-[1.5] border border-dashed border-line-sheet" />
        ))}
      </div>
    </div>
  );
}
