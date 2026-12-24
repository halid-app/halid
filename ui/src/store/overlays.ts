// The overlays (dialogs and sheets): the one on show and those under it, to go back to.

interface OverlaySpec {
  /** Its name for the user: where its keys work, in the Keys dialog. */
  readonly name: string;
  /** The id of the element its focus starts on: its main button, or its list. */
  readonly primary?: string;
  /** `'over'`: whatever is open; `'page'`: in place of another page (Help's); `{ over }`: that one, in place of any other; none: in place of whatever is open. */
  readonly opens?: 'over' | 'page' | { readonly over: string };
  /** The store's state that lives only while it's open: it goes once no open overlay owns it. */
  readonly owns?: readonly string[];
}

const OVERLAYS = {
  keys: { name: 'the shortcut sheet', primary: 'dlg-keys', opens: 'over', owns: ['sheet'] },
  export: { name: 'the Export dialog', primary: 'dlg-export' },
  remove: { name: 'Remove from library', primary: 'dlg-remove', owns: ['removing'] },
  removeScan: { name: 'Remove scan', primary: 'dlg-rmscan', owns: ['pickAfter'] },
  startOver: { name: 'Start over', primary: 'dlg-start-over', owns: ['startingOver'] },
  bringBack: { name: 'Bring back settings', primary: 'dlg-bring-back', owns: ['bringingBack'] },
  delVar: { name: 'Delete variant', primary: 'dlg-delvar', owns: ['pickAfter'] },
  prefs: { name: 'Preferences', primary: 'dlg-prefs' },
  keymap: { name: 'the Keys dialog', primary: 'dlg-keymap', opens: { over: 'prefs' }, owns: ['remap'] },
  replaceKeys: {
    name: 'Replace key changes',
    primary: 'dlg-replace-keys',
    opens: { over: 'keymap' },
    owns: ['replacing'],
  },
  help: { name: 'Help', primary: 'dlg-help' },
  guide: { name: 'the flat-field guide', primary: 'dlg-guide', opens: 'page' },
  welcome: { name: 'Welcome', primary: 'dlg-welcome', opens: 'page' },
  licences: { name: 'Licences', primary: 'dlg-licences', opens: 'page' },
  whatsNew: { name: 'What’s new', primary: 'dlg-whats-new', opens: 'page' },
  setups: { name: 'the setup library', opens: { over: 'prefs' }, owns: ['setupLib'] },
  confirmSetup: { name: 'Use this setup', primary: 'dlg-setup-ok', owns: ['pendingSetup'] },
  importSettings: { name: 'A folder with Halid settings', primary: 'dlg-import-settings' },
  newerSetup: { name: 'A setup edited since', primary: 'dlg-newer-setup', owns: ['newerSetup'] },
  recipes: { name: 'the recipe library', owns: ['named'] },
  presets: { name: 'the export presets', owns: ['named'] },
  update: { name: 'An update', primary: 'dlg-update' },
  relinkNotice: { name: 'Relinked', primary: 'dlg-relink-ok', owns: ['relink'] },
  relinkError: { name: 'Not this scan', primary: 'dlg-relink-another', owns: ['relink'] },
  findScans: { name: 'Find scans', primary: 'dlg-find-scans' },
  changedElsewhere: { name: 'Changed on another computer', primary: 'dlg-changed-elsewhere', opens: 'over' },
  paste: { name: 'Paste settings', primary: 'dlg-paste', owns: ['pasteChoice'] },
  queue: { name: 'the export queue', primary: 'dlg-queue' },
  quit: { name: 'Quit while exporting', primary: 'dlg-quit' },
} as const satisfies Record<string, OverlaySpec>;

type Overlays = typeof OVERLAYS;
export type OverlayId = keyof Overlays;
export type Overlay = OverlayId | null;

export const OVERLAY_IDS = Object.keys(OVERLAYS) as readonly OverlayId[];

export const overlayName = (o: OverlayId): string => OVERLAYS[o].name;

/** Help's pages: one is open at a time, over what the first was opened from. */
export type Page = { [O in OverlayId]: Overlays[O] extends { opens: 'page' } ? O : never }[OverlayId];

type Owned = { [O in OverlayId]: Overlays[O] extends { owns: readonly (infer F)[] } ? F : never }[OverlayId];

export const PRIMARY = Object.fromEntries(
  Object.entries(OVERLAYS).flatMap(([o, spec]: [string, OverlaySpec]) => (spec.primary ? [[o, spec.primary]] : [])),
) as { readonly [O in OverlayId as Overlays[O] extends { primary: string } ? O : never]: string };

export interface OverlayState {
  /** The overlay on show, whose keys are live. */
  overlay: Overlay;
  /** The overlays it was opened over, the first opened first: closing it shows the last. */
  under: OverlayId[];
}

export const initialOverlays = (): OverlayState => ({ overlay: null, under: [] });

/** A change of overlays: which are open, and the state of the ones closed gone. */
type OverlayPatch = OverlayState & { [F in Owned]?: null };

const spec = (o: OverlayId): OverlaySpec => OVERLAYS[o];
const isPage = (o: Overlay) => !!o && spec(o).opens === 'page';
const owned = (stack: readonly OverlayId[]) => new Set(stack.flatMap((o) => spec(o).owns ?? []));

/** `stack` open, the first opened first; what no overlay left open owns goes. */
function stacked(st: OverlayState, stack: readonly OverlayId[]): OverlayPatch {
  const kept = owned(stack);
  const gone = [...owned(st.overlay ? [...st.under, st.overlay] : [])].filter((f) => !kept.has(f));
  return {
    overlay: stack.at(-1) ?? null,
    under: stack.slice(0, -1),
    ...(Object.fromEntries(gone.map((f) => [f, null])) as { [F in Owned]?: null }),
  };
}

/** `o` opened as OVERLAYS says, or over nothing (`'root'`). */
export function opened(st: OverlayState, o: OverlayId, at?: 'root'): OverlayPatch {
  const top = st.overlay;
  const opens = spec(o).opens;
  const under =
    at === 'root' || !top || !opens
      ? []
      : opens === 'page' && isPage(top)
        ? st.under
        : opens === 'over' || opens === 'page' || opens.over === top
          ? [...st.under, top]
          : [];
  return stacked(st, [...under, o]);
}

export const closed = (st: OverlayState): OverlayPatch => stacked(st, st.under);

export const allClosed = (st: OverlayState): OverlayPatch => stacked(st, []);

export interface OverlayHost<O extends OverlayId, P> {
  /** `p`: the state it shows. */
  open(o: O, p?: P, at?: 'root'): void;
  /** Every overlay, whatever was opened over it meanwhile: a dialog's work done, or another page shown. */
  close(p?: P): void;
}

export interface OverlayActions {
  openOverlay(o: OverlayId): void;
  /** Esc, Close: the overlay on show closes, back to the one it was opened over. */
  closeOverlay(): void;
}
