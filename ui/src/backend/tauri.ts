// The desktop app's backend: the engine (crates/halid-engine) behind two Tauri
// commands. `dispatch` sends one command; `subscribe` hands the engine a
// channel that carries every batch of events, in order (SPEC §9.3).
import { Channel, invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { LogicalSize } from '@tauri-apps/api/dpi';
import { getCurrentWebview } from '@tauri-apps/api/webview';
import { currentMonitor, getCurrentWindow } from '@tauri-apps/api/window';
import { open, save } from '@tauri-apps/plugin-dialog';
import { parentOf } from '../lib/paths';
import { MIN_PAGE } from '../domain/display';
import {
  createBackend,
  EngineNotStarted,
  EngineStopped,
  type AppInfo,
  type Backend,
  type NotStarted,
  type UpdateCheck,
} from './client';
import type { Batch, Command, Response } from './contract.gen';
import type { FrameRef, PreviewSize, Previews } from './previews';
import type { Size } from '../domain/shape';

/** A key map's files (FR-KEY-06). */
const KEYMAP_FILTERS = [{ name: 'Halid key map', extensions: ['json'] }];

/** The engine's previews protocol (SPEC §9.4); Windows serves it as http://fc.localhost. */
const BASE =
  typeof navigator !== 'undefined' && navigator.userAgent.includes('Windows')
    ? 'http://fc.localhost/'
    : 'fc://localhost/';

/** A route's URL: each part of its path encoded, as the engine decodes them. */
const url = (...parts: string[]) => BASE + parts.map(encodeURIComponent).join('/');
const q = encodeURIComponent;

const embedded = (ref: FrameRef) => url('embedded', ref.scan, ref.frame);

async function bytes(href: string): Promise<ArrayBuffer> {
  const r = await fetch(href);
  if (!r.ok) throw new Error(`${href}: ${r.status}`);
  return r.arrayBuffer();
}

const frameUrl = (route: string, ref: FrameRef) => url(route, ref.scan, ref.variant, ref.frame);

/** A size as the engine reads it: a proxy's name, or device pixels as `WxH`. */
const sized = (size: PreviewSize | Size) => (typeof size === 'string' ? size : `${size.w}x${size.h}`);

const previews: Previews = {
  frame: (ref, rev, size, before, view = 'final') => ({
    src: `${frameUrl('preview', ref)}?size=${sized(size)}&rev=${rev}${before ? `&before=${before}` : ''}${view === 'final' ? '' : `&view=${view}`}`,
  }),
  ahead: (ref, rev, px) => ({ src: `${frameUrl('ahead', ref)}?rev=${rev}&size=${sized(px)}` }),
  region: (ref, rev, { x, y, w, h }, px, before, view = 'final') => ({
    src: `${frameUrl('region', ref)}?rev=${rev}&rect=${[x, y, w, h].map((v) => v.toFixed(5)).join(',')}&size=${sized(px)}${before ? `&before=${before}` : ''}${view === 'final' ? '' : `&view=${view}`}`,
  }),
  clipMask: (ref, rev, end) => `${frameUrl('clip', ref)}?rev=${rev}&end=${end}`,
  gpu: {
    density: (ref, key) => bytes(`${frameUrl('density', ref)}?key=${q(key)}`),
    look: (ref, rev, before) => bytes(`${frameUrl('look', ref)}?rev=${rev}${before ? `&before=${before}` : ''}`),
    sharp: (ref, key, px, ahead) =>
      bytes(`${frameUrl('density', ref)}?key=${q(key)}&size=${sized(px)}${ahead ? '&ahead=1' : ''}`),
  },
  thumb: (ref, look) => ({ src: url('thumb', ref.scan, ref.frame, look), fallback: embedded(ref) }),
  embedded: (ref) => ({ src: embedded(ref) }),
  listed: (folder, file) => ({ src: url('listed', folder, file) }),
  flat: (path) => ({ src: url('flat', path) }),
};

export async function createTauriBackend(): Promise<Backend> {
  const listeners = new Set<(batch: Batch) => void>();
  const channel = new Channel<Batch>();
  channel.onmessage = (batch) => {
    for (const listener of listeners) listener(batch);
  };
  await invoke('subscribe', { onBatch: channel });
  return createBackend(
    {
      send: (command: Command) =>
        invoke<Response>('dispatch', { command }).catch((e: unknown) => {
          // A string is Tauri's own: a command it couldn't deliver.
          if (typeof e !== 'object' || e === null) throw e;
          const refused = e as { type: 'stopped' } | NotStarted;
          throw refused.type === 'stopped' ? new EngineStopped() : new EngineNotStarted(refused);
        }),
      onBatch(listener) {
        listeners.add(listener);
        return () => listeners.delete(listener);
      },
    },
    previews,
    {
      async chooseFolder(picker) {
        const path = await open({
          directory: true,
          title: picker?.locate ? `Locate ${picker.locate}` : 'Choose a folder of RAW files',
          defaultPath: picker && parentOf(picker.near),
        });
        return typeof path === 'string' ? path : null;
      },
      async chooseRaw(extensions) {
        // Both cases: Linux's file dialogs match extensions case-sensitively.
        const all = [...extensions, ...extensions.map((e) => e.toUpperCase())];
        const path = await open({
          title: 'Choose a flat-field frame',
          filters: [{ name: 'RAW files', extensions: all }],
        });
        return typeof path === 'string' ? path : null;
      },
      onDropFolder(listener) {
        let stop: (() => void) | undefined;
        let stopped = false;
        void getCurrentWebview()
          .onDragDropEvent((e) => {
            if (e.payload.type === 'drop' && e.payload.paths[0]) listener(e.payload.paths[0]);
          })
          .then((unlisten) => (stopped ? unlisten() : (stop = unlisten)));
        return () => {
          stopped = true;
          stop?.();
        };
      },
      onFocus(listener) {
        // The webview's window gets focus as the app's does.
        window.addEventListener('focus', listener);
        return () => window.removeEventListener('focus', listener);
      },
      async chooseExportFolder() {
        const path = await open({ directory: true, title: 'Choose a folder to export into' });
        return typeof path === 'string' ? path : null;
      },
      async chooseKeyMapToSave() {
        return (
          (await save({ title: 'Export the key map', defaultPath: 'halid keys.json', filters: KEYMAP_FILTERS })) ?? null
        );
      },
      async chooseKeyMap() {
        const path = await open({ title: 'Import a key map', filters: KEYMAP_FILTERS });
        return typeof path === 'string' ? path : null;
      },
      async setScale(factor) {
        await getCurrentWebview().setZoom(factor);
        // Never smaller than the page the layout is made for, nor than the screen.
        const monitor = await currentMonitor();
        const screen = monitor?.workArea.size.toLogical(monitor.scaleFactor);
        const fit = (want: number, room: number | undefined) => Math.min(want, room ?? want);
        await getCurrentWindow().setMinSize(
          new LogicalSize(fit(MIN_PAGE.width * factor, screen?.width), fit(MIN_PAGE.height * factor, screen?.height)),
        );
      },
      // The opener plugin's commands, as its JavaScript package calls them.
      openUrl: (url) => invoke('plugin:opener|open_url', { url }),
      thirdPartyNotices: () => invoke<string | null>('third_party_notices'),
      changelog: () => invoke<string | null>('changelog'),
      onMenu(listener) {
        let stop: (() => void) | undefined;
        let stopped = false;
        void listen<string>('menu', (e) => listener(e.payload)).then((unlisten) =>
          stopped ? unlisten() : (stop = unlisten),
        );
        return () => {
          stopped = true;
          stop?.();
        };
      },
      reveal: (path) => invoke('plugin:opener|reveal_item_in_dir', { paths: [path] }),
      quit: () => invoke('quit'),
      onQuitRequested(listener) {
        let stop: (() => void) | undefined;
        let stopped = false;
        void listen('quit-requested', () => listener()).then((unlisten) => (stopped ? unlisten() : (stop = unlisten)));
        return () => {
          stopped = true;
          stop?.();
        };
      },
      log: (message) => void invoke('log_ui', { message }).catch(() => {}),
      appInfo: () => invoke<AppInfo>('app_info'),
      checkUpdate: (force) => invoke<UpdateCheck>('check_update', { force }),
      installUpdate: () => invoke<void>('install_update'),
    },
  );
}
