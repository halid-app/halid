// The export presets (FR-EXP-08): ↵ chooses one, as the Export tab's list does.
import { useShallow } from 'zustand/react/shallow';
import { Fragment } from 'react';
import { runCommand } from '../../commands';
import { settingsLine } from '../../domain/exportJobs';
import { presetSummary } from '../../domain/presets';
import { keyLabel } from '../../keys/describe';
import { show } from '../../keys/hints';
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
          New preset from the settings in use <ButtonKey>{keyLabel('presets.saveAs', ['dialog.presets'])}</ButtonKey>
        </Button>
      }
      detail={
        selected &&
        presetSummary(selected.settings).map(([label, value]) => (
          <Fragment key={label}>
            <span className="text-control text-fg-tertiary">{label}</span>
            <span className="truncate font-mono text-small text-fg-soft" title={value}>
              {value}
            </span>
          </Fragment>
        ))
      }
      about={`${keyLabel('presets.choose', ['dialog.presets'])} chooses this preset and sets every export setting to it, as choosing it in the Export tab or the export dialog’s settings does. A setting changed afterwards leaves the preset as it is: save it again from the Export tab, or as a new one.`}
      use={[show('presets.choose', 'use it')]}
      deleteLabel="Delete preset…"
      empty={
        <>
          <SectionLabel>NO PRESETS YET</SectionLabel>
          <span>
            A preset keeps the export settings in use under a name: New preset from the settings in use, above.
          </span>
        </>
      }
    />
  );
}
