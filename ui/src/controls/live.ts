// The panels' rows from the live stores: as hooks for the components, and
// read once for the keys (commands/controls.ts), from the same functions.
import { useMemo } from 'react';
import { useShallow } from 'zustand/react/shallow';
import type { Control, ControlSpec, Op, Pick as VariantRef, VariantView } from '../backend/contract.gen';
import { DETAIL_TABS } from '../domain/types';
import { useApp, type AppState } from '../store/app';
import { useData, type DataState } from '../store/data';
import { specsByControl, type ControlModel, type Specs } from './model';
import { conversionRows, offlineConversionRows } from './conversion';
import { preferenceRows, type PreferenceActions } from './preferences';
import { controlsIn, type Row } from './rows';
import { sidebarRows, sidebarTabs, type SidebarActions, type SidebarInput } from './sidebar';

const app = () => useApp.getState();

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
};

const PREFERENCE_ACTIONS: PreferenceActions = {
  set: (control, op) => void app().setPreference(control, op),
  selfTest: () => void app().selfTest(true),
};

const specsCache = new WeakMap<readonly ControlSpec[], Specs>();
/** The catalog's specs by control, made once per catalog. */
function specsOf(controls: readonly ControlSpec[]): Specs {
  let specs = specsCache.get(controls);
  if (!specs) specsCache.set(controls, (specs = specsByControl(controls)));
  return specs;
}

type ViewPart = Pick<AppState, 'active' | 'clipping' | 'fineTune' | 'mode' | 'namePreview'>;

const viewPart = (s: AppState): ViewPart => ({
  active: s.active,
  clipping: s.clipping,
  fineTune: s.fineTune,
  mode: s.mode,
  namePreview: s.namePreview,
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
  };
};

function inputOf(view: ViewPart, data: ReturnType<typeof dataPart>): SidebarInput | null {
  const { frame, variant } = data;
  if (!frame || !variant) return null;
  return { ...data, frame, variant, clipping: view.clipping, fineTune: view.fineTune, mode: view.mode, namePreview: view.namePreview };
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
  return useMemo(
    () => (preferences ? preferenceRows(specsOf(controls), values, preview, PREFERENCE_ACTIONS) : []),
    [controls, values, preferences, preview],
  );
}

const rollControl = (control: Control, op: Op) => void app().rollControl(control, op);

/** The roll page's Conversion section: the selected variant's own settings. */
function rollRows(
  sel: VariantRef | null,
  view: VariantView | null,
  controls: readonly ControlSpec[],
  d: Pick<DataState, 'rolls' | 'offline'>,
): Row[] {
  if (!sel) return [];
  const entry = Object.values(d.rolls)
    .flatMap((r) => r.scans)
    .find((e) => e.id === sel.scan);
  const frames = entry?.summary?.frames.length ?? 0;
  if (d.offline[sel.scan]) return offlineConversionRows(frames);
  return view ? conversionRows(specsOf(controls), view, frames, rollControl) : [];
}

export function useConversionRows(): Row[] {
  const sel = useApp((s) => s.rowSel);
  const view = useApp((s) => s.rollVariant);
  const controls = useData((d) => d.catalog.controls);
  const rolls = useData((d) => d.rolls);
  const offline = useData((d) => d.offline);
  return useMemo(() => rollRows(sel, view, controls, { rolls, offline }), [sel, view, controls, rolls, offline]);
}

/** The rows on show now: the Preferences sheet's when it's open, the roll page's, or Edit's tab's. */
export function liveRows(): Row[] {
  const s = app();
  const d = useData.getState();
  if (s.overlay === 'prefs')
    return d.preferences
      ? preferenceRows(specsOf(d.catalog.controls), d.preferenceValues, d.preview, PREFERENCE_ACTIONS)
      : [];
  if (s.screen === 'roll') return rollRows(s.rowSel, s.rollVariant, d.catalog.controls, d);
  if (s.screen !== 'detail') return [];
  const input = inputOf(viewPart(s), dataPart(d, s.active));
  return input ? sidebarRows(s.detailTab, input, ACTIONS) : [];
}

/** A control on show, by its id. */
export const liveControl = (id: string): ControlModel | undefined => controlsIn(liveRows()).find((c) => c.id === id);
