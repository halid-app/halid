// Every scan under a folder (FR-LIB-15): the core sorts what the shell found; this asks where, and shows it.
import { backend } from '../backend';
import type { OverlayHost, OverlayState } from './overlays';
import type { SliceHost } from './slice';

export interface FindActions {
  /** Under `path`, or under the folder the picker asks for. */
  findScans(path?: string): Promise<void>;
  addFound(): Promise<void>;
}

export interface FindHost extends SliceHost<OverlayState>, OverlayHost<'findScans', never> {}

export function findActions(host: FindHost): FindActions {
  return {
    async findScans(path) {
      const root = path ?? (await backend().platform.chooseFolder({ find: true }));
      if (!root) return;
      host.open('findScans');
      await host.send({ type: 'findScans', path: root });
    },
    async addFound() {
      await host.send({ type: 'addFoundScans' });
    },
  };
}

const showing = (s: OverlayState) => s.overlay === 'findScans' || s.under.includes('findScans');

/** However the sheet closes, the search stops and what it found goes: a walk on a share isn't left running. */
export function watchFind(app: { subscribe(listener: (s: OverlayState, prev: OverlayState) => void): unknown }) {
  app.subscribe((s, prev) => {
    if (showing(prev) && !showing(s)) void backend().call({ type: 'closeFindScans' });
  });
}
