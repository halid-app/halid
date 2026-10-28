// The libraries of things the user names and keeps (recipes, FR-ADJ-06;
// export presets, FR-EXP-08), a slice of the app store: which one is open,
// its selected item, and a delete waiting for its confirmation. Each kind
// says how its items are renamed and deleted; the rules are the backend's.
import type { Reply, Request } from '../backend/contract.gen';
import { IDS, resetField, selectField } from './dom';
import { useData } from './data';
import type { Messages } from './messages';
import type { OverlayHost } from './overlays';

export type NamedKind = 'recipes' | 'presets';

export interface NamedLibrary {
  kind: NamedKind;
  /** The selected item, by its place in the list: a rename keeps it. */
  selected: number;
  /** The item whose delete is waiting for a second press. */
  armed: string | null;
}

export interface NamedState {
  named: NamedLibrary | null;
}

export const initialNamed = (): NamedState => ({ named: null });

const KINDS: Record<
  NamedKind,
  {
    names(): string[];
    rename(name: string, to: string): Request;
    remove(name: string): Request;
    deleted(name: string): string;
  }
> = {
  recipes: {
    names: () => useData.getState().recipes.map((r) => r.name),
    rename: (recipe, name) => ({ type: 'updateRecipe', recipe, patch: { name } }),
    remove: (recipe) => ({ type: 'deleteRecipe', recipe }),
    deleted: (name) => `Deleted “${name}” — rolls that use it keep their own copy`,
  },
  presets: {
    names: () => useData.getState().exportPresets.map((p) => p.name),
    rename: (preset, name) => ({ type: 'renameExportPreset', preset, name }),
    remove: (preset) => ({ type: 'deleteExportPreset', preset }),
    deleted: (name) => `Deleted the preset “${name}” — the settings in use stay`,
  },
};

/** The names a library lists, in its order. */
const namesOf = (kind: NamedKind) => KINDS[kind].names();

export interface NamedActions {
  /** Open a library on an item, by its place or its name. */
  openNamed(kind: NamedKind, select?: number | string): void;
  selectNamed(at: number): void;
  /** ↑ ↓: the item above or below. */
  moveNamed(by: number): void;
  /** ↵: edit its name. */
  enterNamed(): void;
  /** The selected item's name, when its field is left. */
  renameNamed(name: string): Promise<void>;
  /** Delete: the first press asks, the second deletes. */
  deleteNamed(): Promise<void>;
}

export interface NamedHost extends OverlayHost<NamedKind, Partial<NamedState>> {
  state(): NamedState;
  set(p: Partial<NamedState>): void;
  send(command: Request, messages?: Messages): Promise<Reply | null>;
  toast(msg: string): void;
}

/** The selected item's name field, ready to be typed over. */
export const editName = () => selectField(IDS.namedName);

export function namedActions(host: NamedHost): NamedActions {
  const lib = () => host.state().named;
  const clamp = (kind: NamedKind, at: number) => Math.max(0, Math.min(namesOf(kind).length - 1, at));
  const patch = (p: Partial<NamedLibrary>) => {
    const l = lib();
    if (l) host.set({ named: { ...l, ...p } });
  };
  const selected = () => {
    const l = lib();
    return l ? namesOf(l.kind)[l.selected] : undefined;
  };

  return {
    openNamed(kind, select = 0) {
      const at = typeof select === 'number' ? select : namesOf(kind).indexOf(select);
      host.open(kind, { named: { kind, selected: clamp(kind, at), armed: null } });
    },
    selectNamed(at) {
      const l = lib();
      if (l) patch({ selected: clamp(l.kind, at), armed: null });
    },
    moveNamed(by) {
      const l = lib();
      if (l) patch({ selected: clamp(l.kind, l.selected + by), armed: null });
    },
    enterNamed() {
      if (selected() !== undefined) editName();
    },
    async renameNamed(to) {
      const l = lib();
      const name = selected();
      if (!l || name === undefined || to === name) return;
      // Refused (a name another has, or none), the field shows the old one again.
      if (!(await host.send(KINDS[l.kind].rename(name, to)))) resetField(IDS.namedName);
    },
    async deleteNamed() {
      const l = lib();
      const name = selected();
      if (!l || name === undefined) return;
      if (l.armed !== name) return patch({ armed: name });
      if (!(await host.send(KINDS[l.kind].remove(name)))) return;
      patch({ selected: clamp(l.kind, l.selected), armed: null });
      host.toast(KINDS[l.kind].deleted(name));
    },
  };
}
