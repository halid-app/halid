// The engine behind two Tauri commands (§9.3): `dispatch` one command, `subscribe` every batch, in order.
import { Channel, invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { LogicalSize, PhysicalPosition, PhysicalSize } from '@tauri-apps/api/dpi';
import { getCurrentWebview } from '@tauri-apps/api/webview';
import { currentMonitor, getCurrentWindow } from '@tauri-apps/api/window';
import { open, save } from '@tauri-apps/plugin-dialog';
import { parentOf } from '../lib/paths';
import { MIN_PAGE, onScreen } from '../domain/display';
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

const KEYMAP_FILTERS = [{ name: 'Halid key map', extensions: ['json'] }];

/** Windows serves the previews protocol (§9.4) as http://fc.localhost. */
const BASE =
  typeof navigator !== 'undefined' && navigator.userAgent.includes('Windows')
    ? 'http://fc.localhost/'
    : 'fc://localhost/';

/** Each part of the path encoded, as the engine decodes them. */
const url = (...parts: string[]) => BASE + parts.map(encodeURIComponent).join('/');
const q = encodeURIComponent;

const embedded = (ref: FrameRef) => url('embedded', ref.scan, ref.frame);

async function bytes(href: string): Promise<ArrayBuffer> {
  const r = await fetch(href);
  if (!r.ok) throw new Error(`${href}: ${r.status}`);
  return r.arrayBuffer();
}

const frameUrl = (route: string, ref: FrameRef) => url(route, ref.scan, ref.variant, ref.frame);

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
          title: picker?.locate
            ? `Locate ${picker.locate}`
            : picker?.find
              ? 'Choose a folder to search for scans'
              : 'Choose a folder of RAW files',
          defaultPath: picker?.near && parentOf(picker.near),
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
        const win = getCurrentWindow();
        const [monitor, before, inner] = await Promise.all([currentMonitor(), win.outerSize(), win.innerSize()]);
        // Never smaller than the page the layout is made for, nor than the screen less the window's own bars.
        const area = monitor?.workArea.size;
        const room =
          area &&
          new PhysicalSize(
            area.width - (before.width - inner.width),
            area.height - (before.height - inner.height),
          ).toLogical(monitor.scaleFactor);
        const fit = (want: number, most: number | undefined) => Math.min(want, most ?? want);
        const least = new LogicalSize(
          fit(MIN_PAGE.width * factor, room?.width),
          fit(MIN_PAGE.height * factor, room?.height),
        );
        await win.setMinSize(least);
        if (!monitor) return;
        // The minimum grows the window from its top-left corner, so a low window would run off the screen (#748); worked out, as Linux grows it later.
        const min = least.toPhysical(monitor.scaleFactor);
        const size = {
          width: Math.max(before.width, Math.ceil(min.width) + before.width - inner.width),
          height: Math.max(before.height, Math.ceil(min.height) + before.height - inner.height),
        };
        if (size.width === before.width && size.height === before.height) return;
        const at = await win.outerPosition();
        const to = onScreen({ ...at, ...size }, { ...monitor.workArea.position, ...monitor.workArea.size });
        if (to.x !== at.x || to.y !== at.y) await win.setPosition(new PhysicalPosition(to.x, to.y));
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
      downloadUpdate: () => invoke<void>('download_update'),
      installUpdate: () => invoke<void>('install_update'),
    },
  );
}
