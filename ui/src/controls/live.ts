// The panels' rows from the live stores: as hooks for the components, and
// read once for the keys (commands/controls.ts), from the same functions.
import { useMemo } from 'react';
import { useShallow } from 'zustand/react/shallow';
import type { ControlSpec } from '../backend/contract.gen';
import { DETAIL_TABS } from '../domain/types';
import { useApp, type AppState } from '../store/app';
import { useData, type DataState } from '../store/data';
import { specsByControl, type ControlModel, type Specs } from './model';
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
  openExport: () => app().openExport(),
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

type ViewPart = Pick<AppState, 'active' | 'clipping' | 'fineTune' | 'mode'>;

const viewPart = (s: AppState): ViewPart => ({
  active: s.active,
  clipping: s.clipping,
  fineTune: s.fineTune,
  mode: s.mode,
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
  };
};

function inputOf(view: ViewPart, data: ReturnType<typeof dataPart>): SidebarInput | null {
  const { frame, variant } = data;
  if (!frame || !variant) return null;
  return { ...data, frame, variant, clipping: view.clipping, fineTune: view.fineTune, mode: view.mode };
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

/** The rows on show now: the Preferences sheet's when it's open, else Edit's tab's. */
export function liveRows(): Row[] {
  const s = app();
  const d = useData.getState();
  if (s.overlay === 'prefs')
    return d.preferences
      ? preferenceRows(specsOf(d.catalog.controls), d.preferenceValues, d.preview, PREFERENCE_ACTIONS)
      : [];
  if (s.screen !== 'detail') return [];
  const input = inputOf(viewPart(s), dataPart(d, s.active));
  return input ? sidebarRows(s.detailTab, input, ACTIONS) : [];
}

/** A control on show, by its id. */
export const liveControl = (id: string): ControlModel | undefined => controlsIn(liveRows()).find((c) => c.id === id);
