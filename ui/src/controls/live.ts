// The panels' rows from the live stores: hooks for the components, and read once for the keys, by the same functions.
import { useMemo } from 'react';
import { useShallow } from 'zustand/react/shallow';
import type {
  Control,
  ControlSpec,
  ExportPlan,
  Format,
  Op,
  Pick as VariantRef,
  Preferences,
} from '../backend/contract.gen';
import { findScan, sameVariant, scanNameIn } from '../domain/rolls';
import { DETAIL_TABS } from '../domain/types';
import { useApp, type AppState } from '../store/app';
import { useData, type DataState } from '../store/data';
import { selectedCount } from '../store/selection';
import { specsByControl, type ControlModel, type Specs } from './model';
import { formatOptions } from '../domain/formats';
import { NO_VALUES } from '../domain/library';
import { isSingleDay } from '../store/roll';
import { filterChoice, mirroredChoice, processChoice, SEGMENTED_FILTERS, shotChoice } from './choices';
import { conversionRows, formatControl, offlineConversionRows } from './conversion';
import { exportRows, type ExportActions, type ExportInput } from './export';
import { preferenceRows, type PreferenceActions, type PreferenceInput } from './preferences';
import { controlRow, controlsIn, type Row } from './rows';
import { sidebarRows, sidebarTabs, type SidebarActions, type SidebarInput } from './sidebar';

const app = () => useApp.getState();

/** Edit's Export tab's, and the export dialog's. */
const EXPORT_ACTIONS: ExportActions = {
  set: (control, op) => void app().setPreference(control, op),
  chooseFolder: () => void app().chooseExportFolder(),
  exportFrame: () => void app().openExport('frame'),
  exportRoll: () => void app().openExport(),
  choosePreset: (preset) => void app().choosePreset(preset),
  savePreset: () => void app().savePreset(),
  savePresetAs: () => void app().savePresetAs(),
  openPresets: () => app().openNamed('presets'),
};

const ACTIONS: SidebarActions = {
  control: (control, op, drag) => void app().control(control, op, drag),
  setClipping: (on) => app().setClipping(on),
  setFineTune: (on) => app().setFineTune(on),
  startMode: (kind) => app().startMode(kind),
  cancelMode: () => app().cancelMode(),
  detectAgain: () => void app().detectAgain(),
  teachRoll: () => void app().teachRoll(),
  resetCrop: () => app().resetCrop(),
  geometryTo: (to) => void app().applyGeometry(to),
  export: EXPORT_ACTIONS,
};

const PREFERENCE_ACTIONS: PreferenceActions = {
  set: (control, op) => void app().setPreference(control, op),
  selfTest: () => void app().selfTest(true),
  changeKeys: () => app().openRemap(),
  openSetups: () => app().openSetups(),
};

/** The keys changed are the preset's in use. */
const preferenceInput = (
  controls: readonly ControlSpec[],
  d: Pick<DataState, 'preferenceValues' | 'preview' | 'keymap' | 'setups'> & { preferences: Preferences },
): PreferenceInput => ({
  specs: specsOf(controls),
  values: d.preferenceValues,
  preview: d.preview,
  keysChanged: d.keymap.filter((o) => o.preset === d.preferences.keys).map((o) => o.command),
  setups: d.setups.length,
});

const presetsOf = (d: Pick<DataState, 'exportPresets' | 'presetChanged' | 'preferences'>): ExportInput['presets'] => ({
  list: d.exportPresets,
  chosen: d.preferences?.exportPreset ?? null,
  changed: d.presetChanged,
});

const specsCache = new WeakMap<readonly ControlSpec[], Specs>();
function specsOf(controls: readonly ControlSpec[]): Specs {
  let specs = specsCache.get(controls);
  if (!specs) specsCache.set(controls, (specs = specsByControl(controls)));
  return specs;
}

/** `selected`: how many frames are (FR-ROLL-03). */
type ViewPart = Pick<AppState, 'active' | 'clipping' | 'fineTune' | 'mode' | 'namePreview'> & { selected: number };

const viewPart = (s: AppState): ViewPart => ({
  active: s.active,
  clipping: s.clipping,
  fineTune: s.fineTune,
  mode: s.mode,
  namePreview: s.namePreview,
  selected: selectedCount(s),
});

const dataPart = (d: DataState, active: number) => {
  const ids = d.open?.frameIds ?? [];
  const id = ids[Math.max(0, Math.min(ids.length - 1, active))];
  return {
    specs: specsOf(d.catalog.controls),
    frame: id ? d.frames[id] : undefined,
    variant: d.open?.variant,
    frames: ids.length,
    preferences: d.preferenceValues,
    tokens: d.catalog.tokens,
    // Each by itself, so the shallow compare keeps them while they're the same.
    exportPresets: d.exportPresets,
    presetChanged: d.presetChanged,
    exportPreset: d.preferences?.exportPreset ?? null,
  };
};

function inputOf(view: ViewPart, data: ReturnType<typeof dataPart>): SidebarInput | null {
  const { frame, variant, exportPresets, presetChanged, exportPreset, ...rest } = data;
  if (!frame || !variant) return null;
  return {
    ...rest,
    presets: { list: exportPresets, chosen: exportPreset, changed: presetChanged },
    frame,
    variant,
    clipping: view.clipping,
    fineTune: view.fineTune,
    mode: view.mode,
    namePreview: view.namePreview,
    selected: view.selected,
  };
}

export function useSidebarTabs() {
  const view = useApp(useShallow(viewPart));
  const data = useData(useShallow((d) => dataPart(d, view.active)));
  return useMemo(() => {
    const input = inputOf(view, data);
    return input && sidebarTabs(DETAIL_TABS, input, ACTIONS);
  }, [view, data]);
}

export function usePreferenceRows(): Row[] {
  const controls = useData((d) => d.catalog.controls);
  const values = useData((d) => d.preferenceValues);
  // The keys it lists follow the preset, which the key map reads from the preferences.
  const preferences = useData((d) => d.preferences);
  const preview = useData((d) => d.preview);
  const keymap = useData((d) => d.keymap);
  const setups = useData((d) => d.setups);
  return useMemo(
    () =>
      preferences
        ? preferenceRows(
            preferenceInput(controls, { preferenceValues: values, preview, keymap, setups, preferences }),
            PREFERENCE_ACTIONS,
          )
        : [],
    [controls, values, preferences, preview, keymap, setups],
  );
}

/** The Export tab's, without its buttons, named by the plan. */
function dialogRows(
  plan: ExportPlan | null,
  d: Pick<DataState, 'catalog' | 'preferenceValues' | 'exportPresets' | 'presetChanged' | 'preferences'>,
): Row[] {
  if (!plan) return [];
  const input = {
    specs: specsOf(d.catalog.controls),
    values: d.preferenceValues,
    tokens: d.catalog.tokens,
    preview: plan.preview,
    presets: presetsOf(d),
  };
  return exportRows(input, EXPORT_ACTIONS, false);
}

export function useExportDialogRows(): Row[] {
  const plan = useApp((s) => s.exportPlan);
  const catalog = useData((d) => d.catalog);
  const preferenceValues = useData((d) => d.preferenceValues);
  const exportPresets = useData((d) => d.exportPresets);
  const presetChanged = useData((d) => d.presetChanged);
  const preferences = useData((d) => d.preferences);
  return useMemo(
    () => dialogRows(plan, { catalog, preferenceValues, exportPresets, presetChanged, preferences }),
    [plan, catalog, preferenceValues, exportPresets, presetChanged, preferences],
  );
}

const rollControl = (control: Control, op: Op) => void app().rollControl(control, op);
const setFormat = (format: Format) => app().setFormat(format);
const rollRecipe = (recipe: string | null) => void app().rollRecipe(recipe);

function rollRows(
  sel: VariantRef | null,
  controls: readonly ControlSpec[],
  d: Pick<DataState, 'rolls' | 'offline' | 'recipes' | 'preferences' | 'rollVariant'>,
): Row[] {
  const found = findScan(d.rolls, sel?.scan);
  if (!sel || !found) return [];
  const frames = found.entry.summary?.frames.length ?? 0;
  const variant = found.entry.summary?.variants.find((v) => v.id === sel.variant)?.name ?? '';
  const name = `${scanNameIn(found.roll, sel.scan)} · ${variant}`;
  if (d.offline[sel.scan]) return offlineConversionRows(name, frames);
  const view = d.rollVariant;
  if (!view || !sameVariant(sel, { scan: view.scan, variant: view.meta.id }) || !d.preferences) return [];
  const recipes = { recipes: d.recipes, convention: d.preferences.steps, set: rollRecipe };
  return conversionRows(specsOf(controls), view, name, frames, rollControl, recipes);
}

export function useConversionRows(): Row[] {
  const sel = useApp((s) => s.rowSel);
  const rollVariant = useData((d) => d.rollVariant);
  const controls = useData((d) => d.catalog.controls);
  const rolls = useData((d) => d.rolls);
  const offline = useData((d) => d.offline);
  const recipes = useData((d) => d.recipes);
  const preferences = useData((d) => d.preferences);
  return useMemo(
    () => rollRows(sel, controls, { rolls, offline, recipes, preferences, rollVariant }),
    [sel, controls, rolls, offline, recipes, preferences, rollVariant],
  );
}

function liveRows(): Row[] {
  const s = app();
  const d = useData.getState();
  if (s.overlay === 'export') return s.exportSettingsOpen ? dialogRows(s.exportPlan, d) : [];
  if (s.overlay === 'prefs')
    return d.preferences
      ? preferenceRows(preferenceInput(d.catalog.controls, { ...d, preferences: d.preferences }), PREFERENCE_ACTIONS)
      : [];
  if (s.screen === 'roll') {
    const roll = s.rollId ? d.rolls[s.rollId] : undefined;
    const format = roll ? [controlRow(formatControl(formatOptions(), roll.format, setFormat))] : [];
    return [...rollRows(s.rowSel, d.catalog.controls, d), ...format];
  }
  if (s.screen !== 'detail') return [];
  const input = inputOf(viewPart(s), dataPart(d, s.active));
  return input ? sidebarRows(s.detailTab, input, ACTIONS) : [];
}

/** The choices on show that aren't settings: a form's, the library's filters. */
function choiceRows(): Row[] {
  const s = app();
  const d = useData.getState();
  const custom = s.stock.custom;
  const roll = s.rollId ? d.rolls[s.rollId] : undefined;
  const setup = d.setups.find((x) => x.id === s.setupLib?.selected);
  const values = d.view?.values ?? NO_VALUES;
  return [
    ...(custom ? [processChoice(custom.process, (process) => s.stockCustomSet({ process }))] : []),
    ...(s.screen === 'roll' && roll ? [shotChoice(isSingleDay(s, roll), s.setShotMode)] : []),
    ...(s.overlay === 'setups' && setup
      ? [mirroredChoice(setup.mirrored, (m) => void s.updateSetup({ mirrored: m }))]
      : []),
    ...(s.screen === 'library'
      ? SEGMENTED_FILTERS.map((k) => filterChoice(k, s.query.filters, values, s.setFilter))
      : []),
  ].map(controlRow);
}

export const liveControl = (id: string): ControlModel | undefined =>
  controlsIn([...liveRows(), ...choiceRows()]).find((c) => c.id === id);
