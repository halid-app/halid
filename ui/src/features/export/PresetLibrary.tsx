// The export presets (FR-EXP-08): each a name for every export setting,
// made from the settings in use. Choosing one is the Export tab's.
import { useShallow } from 'zustand/react/shallow';
import { Fragment } from 'react';
import { runCommand } from '../../commands';
import { settingsLine } from '../../domain/exportJobs';
import { presetSummary } from '../../domain/presets';
import { keyLabel } from '../../keys/describe';
import { useApp } from '../../store/app';
import { useData } from '../../store/data';
import { Button, ButtonKey, SectionLabel } from '../../ui';
import { NamedLibrary } from '../app/NamedLibrary';

export function PresetLibrary() {
  const presets = useData(useShallow((d) => d.exportPresets));
  const at = useApp((s) => (s.named?.kind === 'presets' ? s.named.selected : 0));
  const selected = presets[Math.min(at, presets.length - 1)];
  return (
    <NamedLibrary
      kind="presets"
      title="Export presets"
      sub="Every export setting, under a name"
      component="PresetLibrary"
      rows={presets.map((p) => ({ name: p.name, lines: [settingsLine(p.settings, false)] }))}
      action={
        <Button size="28" className="flex-none text-small" onClick={() => runCommand('presets.saveAs')}>
          From the settings in use <ButtonKey>{keyLabel('presets.saveAs', ['dialog.presets'])}</ButtonKey>
        </Button>
      }
      detail={
        selected &&
        presetSummary(selected.settings).map(([label, value]) => (
          <Fragment key={label}>
            <span className="text-[12.5px] text-fg-tertiary">{label}</span>
            <span className="truncate font-mono text-[12px] text-fg-soft" title={value}>
              {value}
            </span>
          </Fragment>
        ))
      }
      about="Choosing a preset, in the Export tab or the export dialog’s settings, sets every export setting to it. A setting changed afterwards leaves the preset as it is: save it again there, or as a new one."
      deleteLabel="Delete preset…"
      empty={
        <>
          <SectionLabel>NO PRESETS YET</SectionLabel>
          <span>A preset keeps the export settings in use under a name: From the settings in use, above.</span>
        </>
      }
    />
  );
}
