import { useEffect, useState, type ReactNode } from 'react';
import { backend } from '../../backend';
import type { FolderListing } from '../../backend/contract.gen';
import { showDay, showTime, toIso } from '../../domain/dates';
import { formatOptions } from '../../domain/formats';
import { importFrames, useApp, type ImportState } from '../../store/app';
import { useData } from '../../store/data';
import { Button, Frame, ProgressBar, Segmented, SectionLabel, Select, TextField } from '../atoms';
import { DateRangeField, Notice, RadioCard, StockPicker } from '../molecules';
import { FormGrid, FormLabel } from './RollMetadataForm';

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
  const chooseFolder = useApp.getState().chooseFolder;
  const l = imp.listing;
  const summary: [string, string][] = l
    ? [
        ['Files', filesText(l)],
        ...(l.captured ? [['Captured', capturedText(l.captured)] as [string, string]] : []),
        ...(l.flatField ? [['Looks like a flat-field', `${l.flatField} (even, no detail)`] as [string, string]] : []),
        ['Frames', String(importFrames(l))],
      ]
    : [];
  return (
    <div className="flex flex-col gap-[18px]">
      <Title>Choose a folder of RAW files</Title>
      <div className="flex gap-2.5">
        <div
          className={`flex h-[34px] flex-1 items-center rounded-control border border-line bg-field px-3 font-mono text-[12.5px] ${l ? 'text-fg' : 'text-fg-faint'}`}
        >
          {l?.path ?? 'No folder chosen'}
        </div>
        <Button className="h-[34px] px-3.5" onClick={() => void chooseFolder()}>
          Choose folder…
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
    </div>
  );
}

export function RollStep({ imp }: { imp: ImportState }) {
  const order = useData((d) => d.order);
  const rolls = useData((d) => d.rolls);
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

/** The name the backend will give the new roll (FR-LIB-06). */
function useSuggestedName(imp: ImportState) {
  const [name, setName] = useState<string | null>(null);
  const stock = imp.stock;
  const start = toIso(imp.from);
  const end = toIso(imp.to);
  useEffect(() => {
    let live = true;
    const shot = { start: start ?? undefined, end: end ?? undefined };
    void backend()
      .call({ type: 'suggestRollName', stock, shot })
      .then((r) => live && r.type === 'rollName' && setName(r.name));
    return () => {
      live = false;
    };
  }, [stock, start, end]);
  return name;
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
          title={imp.listing?.flatField ?? 'No flat-field found'}
          titleClassName="font-mono"
          sub={imp.listing?.flatField ? 'Detected as a flat-field · recommended' : 'None of the files looks like one'}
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

export function ProgressStep({ imp }: { imp: ImportState }) {
  const total = importFrames(imp.listing);
  const done = imp.progress >= total && !!imp.imported;
  const scan = imp.imported?.scan;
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
        {scan &&
          Array.from({ length: Math.min(imp.progress, total) }, (_, i) => (
            <Frame
              key={i}
              picture={backend().previews.embedded({
                scan,
                variant: 'default',
                frame: `f${String(i + 1).padStart(3, '0')}`,
                index: i + 1,
              })}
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
