// The panels' rows from the live stores: as hooks for the components, and
// read once for the keys (commands/controls.ts), from the same functions.
import { useMemo } from 'react';
import { useShallow } from 'zustand/react/shallow';
import type {
  Control,
  ControlSpec,
  ExportPlan,
  Op,
  Pick as VariantRef,
  Preferences,
  VariantView,
} from '../backend/contract.gen';
import { DETAIL_TABS } from '../domain/types';
import { useApp, type AppState } from '../store/app';
import { useData, type DataState } from '../store/data';
import { selectedRange } from '../store/selection';
import { specsByControl, type ControlModel, type Specs } from './model';
import { conversionRows, offlineConversionRows } from './conversion';
import { exportRows, type ExportActions, type ExportInput } from './export';
import { preferenceRows, type PreferenceActions, type PreferenceInput } from './preferences';
import { controlsIn, type Row } from './rows';
import { sidebarRows, sidebarTabs, type SidebarActions, type SidebarInput } from './sidebar';

const app = () => useApp.getState();

/** What the export settings' preset rows do (FR-EXP-08). */
function presetActs(): Pick<ExportActions, 'choosePreset' | 'savePreset' | 'savePresetAs' | 'openPresets'> {
  return {
    choosePreset: (preset) => void app().choosePreset(preset),
    savePreset: () => void app().savePreset(),
    savePresetAs: () => void app().savePresetAs(),
    openPresets: () => app().openNamed('presets'),
  };
}

const ACTIONS: SidebarActions = {
  control: (control, op, drag) => void app().control(control, op, drag),
  setClipping: (on) => app().setClipping(on),
  setFineTune: (on) => app().setFineTune(on),
  startMode: (kind) => app().startMode(kind),
  cancelMode: () => app().cancelMode(),
  detectAgain: () => void app().detectAgain(),
  resetCrop: () => app().resetCrop(),
  openExport: () => void app().openExport(),
  exportFrame: () => void app().openExport('frame'),
  setPreference: (control, op) => void app().setPreference(control, op),
  chooseExportFolder: () => void app().chooseExportFolder(),
  geometryTo: (to) => void app().applyGeometry(to),
  ...presetActs(),
};

const PREFERENCE_ACTIONS: PreferenceActions = {
  set: (control, op) => void app().setPreference(control, op),
  selfTest: () => void app().selfTest(true),
  changeKeys: () => app().openRemap(),
};

/** Preferences' input: the keys changed are the preset's in use. */
const preferenceInput = (
  controls: readonly ControlSpec[],
  d: Pick<DataState, 'preferenceValues' | 'preview' | 'keymap'> & { preferences: Preferences },
): PreferenceInput => ({
  specs: specsOf(controls),
  values: d.preferenceValues,
  preview: d.preview,
  keysChanged: d.keymap.filter((o) => o.preset === d.preferences.keys).length,
});

const EXPORT_ACTIONS: ExportActions = {
  set: (control, op) => void app().setPreference(control, op),
  chooseFolder: () => void app().chooseExportFolder(),
  exportFrame: () => void app().openExport('frame'),
  exportRoll: () => void app().openExport(),
  ...presetActs(),
};

/** The export presets' input (FR-EXP-08): the list, the chosen one, and whether the settings moved since. */
const presetsOf = (d: Pick<DataState, 'exportPresets' | 'presetChanged' | 'preferences'>): ExportInput['presets'] => ({
  list: d.exportPresets,
  chosen: d.preferences?.exportPreset ?? null,
  changed: d.presetChanged,
});

const specsCache = new WeakMap<readonly ControlSpec[], Specs>();
/** The catalog's specs by control, made once per catalog. */
function specsOf(controls: readonly ControlSpec[]): Specs {
  let specs = specsCache.get(controls);
  if (!specs) specsCache.set(controls, (specs = specsByControl(controls)));
  return specs;
}

/** The app store's part: `selected` is how many frames are (FR-ROLL-03). */
type ViewPart = Pick<AppState, 'active' | 'clipping' | 'fineTune' | 'mode' | 'namePreview'> & { selected: number };

const viewPart = (s: AppState): ViewPart => ({
  active: s.active,
  clipping: s.clipping,
  fineTune: s.fineTune,
  mode: s.mode,
  namePreview: s.namePreview,
  selected: (([lo, hi]) => hi - lo + 1)(selectedRange(s)),
});

/** The open scan's part: the active frame (clamped to the scan) and its variant. */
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

/** Edit's sidebar: every tab, with its rows and changes. Null without an open frame. */
export function useSidebarTabs() {
  const view = useApp(useShallow(viewPart));
  const data = useData(useShallow((d) => dataPart(d, view.active)));
  return useMemo(() => {
    const input = inputOf(view, data);
    return input && sidebarTabs(DETAIL_TABS, input, ACTIONS);
  }, [view, data]);
}

/** The Preferences sheet's rows. */
export function usePreferenceRows(): Row[] {
  const controls = useData((d) => d.catalog.controls);
  const values = useData((d) => d.preferenceValues);
  // The keys it lists follow the preset, which the key map reads from the preferences.
  const preferences = useData((d) => d.preferences);
  const preview = useData((d) => d.preview);
  const keymap = useData((d) => d.keymap);
  return useMemo(
    () =>
      preferences
        ? preferenceRows(
            preferenceInput(controls, { preferenceValues: values, preview, keymap, preferences }),
            PREFERENCE_ACTIONS,
          )
        : [],
    [controls, values, preferences, preview, keymap],
  );
}

/** The export dialog's settings (v7's Settings ▸): the Export tab's, without its buttons, named by the plan. */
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
const rollRecipe = (recipe: string | null) => void app().rollRecipe(recipe);

/** The roll page's Conversion section: the selected variant's own settings. */
function rollRows(
  sel: VariantRef | null,
  view: VariantView | null,
  controls: readonly ControlSpec[],
  d: Pick<DataState, 'rolls' | 'offline' | 'recipes' | 'preferences'>,
): Row[] {
  if (!sel) return [];
  const entry = Object.values(d.rolls)
    .flatMap((r) => r.scans)
    .find((e) => e.id === sel.scan);
  const frames = entry?.summary?.frames.length ?? 0;
  if (d.offline[sel.scan]) return offlineConversionRows(frames);
  if (!view || !d.preferences) return [];
  const recipes = { recipes: d.recipes, convention: d.preferences.steps, set: rollRecipe };
  return conversionRows(specsOf(controls), view, frames, rollControl, recipes);
}

export function useConversionRows(): Row[] {
  const sel = useApp((s) => s.rowSel);
  const view = useApp((s) => s.rollVariant);
  const controls = useData((d) => d.catalog.controls);
  const rolls = useData((d) => d.rolls);
  const offline = useData((d) => d.offline);
  const recipes = useData((d) => d.recipes);
  const preferences = useData((d) => d.preferences);
  return useMemo(
    () => rollRows(sel, view, controls, { rolls, offline, recipes, preferences }),
    [sel, view, controls, rolls, offline, recipes, preferences],
  );
}

/** The rows on show now: an open dialog's settings, the roll page's, or Edit's tab's. */
function liveRows(): Row[] {
  const s = app();
  const d = useData.getState();
  if (s.overlay === 'export') return s.exportSettingsOpen ? dialogRows(s.exportPlan, d) : [];
  if (s.overlay === 'prefs')
    return d.preferences
      ? preferenceRows(preferenceInput(d.catalog.controls, { ...d, preferences: d.preferences }), PREFERENCE_ACTIONS)
      : [];
  if (s.screen === 'roll') return rollRows(s.rowSel, s.rollVariant, d.catalog.controls, d);
  if (s.screen !== 'detail') return [];
  const input = inputOf(viewPart(s), dataPart(d, s.active));
  return input ? sidebarRows(s.detailTab, input, ACTIONS) : [];
}

/** A control on show, by its id. */
export const liveControl = (id: string): ControlModel | undefined => controlsIn(liveRows()).find((c) => c.id === id);
