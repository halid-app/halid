// The mock's renders: placeholder photos with a faked look, and generated
// histograms. They read the frames' settings from the mock disk, as the app's
// renderer reads them from the engine.
import type { BeforeShows, FolderListing, FormatInfo, FrameEdit, RenderStats } from '../contract.gen';
import type { FrameRef, Picture, Previews } from '../previews';
import { captureBackdrop, mockCapture } from '../../mock/capture';
import {
  clipMaskUrl,
  FLAT_FIELD_URL,
  flatPictureUrl,
  look,
  mockPixels,
  photoUrl,
  plainInversion,
  stats,
  type MockPixels,
} from '../../mock/preview';
import { FLAT_FILES } from '../../mock/seed';
import type { MockDisk, ScanFolder } from './disk';

/** A format as the core's catalog has it. */
export type Formats = (format: FormatInfo['format']) => FormatInfo | undefined;

/** Where the frame lies on the mock's capture of a roll of this format. */
export const captureOf = (formats: Formats, format: FormatInfo['format']) => {
  const info = formats(format);
  return mockCapture(info?.aspect ?? 1.5, info?.sprockets ?? true);
};

/** Whether a sample flat-field file is portrait: its check finds it turned from the scans. */
function portraitFlat(path: string) {
  const flat = FLAT_FILES[path];
  return flat !== 'missing' && !!flat?.warnings.some((w) => w.type === 'orientationMismatch' && w.flat[0] < w.flat[1]);
}

/** A C-41 negative's orange mask, multiplied over the mock's inverted photo. */
const NEGATIVE_TINT = 'rgb(232,150,92)';
/** The mock's photo turned back into its negative. */
const NEGATIVE_FILTER = 'invert(1) contrast(0.8)';

class MockPixelsCache {
  private cache = new Map<string, MockPixels[]>();

  get(key: string, n: number, bw: boolean): MockPixels[] {
    const id = `${key}/${n}/${bw}`;
    let px = this.cache.get(id);
    if (!px) this.cache.set(id, (px = mockPixels(key, n, bw)));
    return px;
  }
}

interface Resolved {
  folder: ScanFolder;
  edit: FrameEdit;
  bw: boolean;
  px: MockPixels;
}

export function mockRenderer(disk: MockDisk, formats: Formats, listed: () => FolderListing | null) {
  const pixels = new MockPixelsCache();

  const resolve = (ref: FrameRef): Resolved | undefined => {
    const path = disk.pathOf(ref.scan);
    const folder = path ? disk.folder(path) : undefined;
    const variant = folder?.variants.get(ref.variant);
    const edit = variant?.frames[ref.frame];
    if (!folder || !variant || !edit) return undefined;
    const bw = variant.variant.filmType === 'bw';
    const px = pixels.get(folder.pixels.pixels, folder.file.scan.frames.length, bw)[ref.index - 1];
    return px && { folder, edit, bw, px };
  };

  const picture = (ref: FrameRef, before: BeforeShows | null, big: boolean): Picture => {
    const r = resolve(ref);
    if (!r) return { src: '' };
    const aspect = formats(r.folder.file.roll.format)?.aspect ?? 1.5;
    return {
      src: photoUrl(r.folder.pixels.photo, ref.index, aspect, big),
      ...(before === 'uncorrected'
        ? plainInversion(r.bw)
        : look(r.px.cast, before ? null : r.edit.lab, r.bw, r.px.night)),
    };
  };

  const previews: Previews = {
    frame: (ref, _rev, size, before, view = 'final') => {
      const p = picture(ref, before, size !== 'tile');
      const r = resolve(ref);
      if (!r || (view !== 'negative' && view !== 'capture')) return p;
      // The whole capture: the photo on its strip in the holder, as the
      // negative (turned round, under the film's mask) or converted.
      const negative = view === 'negative';
      const roll = r.folder.file.roll;
      const capture = captureOf(formats, roll.format);
      const backdrop = captureBackdrop(capture, {
        negative,
        bw: r.bw,
        stock: roll.stock?.name ?? '',
        index: ref.index,
      });
      const film = negative ? { filter: NEGATIVE_FILTER, tint: r.bw ? undefined : NEGATIVE_TINT } : p;
      return { src: p.src, ...film, backdrop, inset: capture.frame };
    },
    ahead: (ref, rev, px) => previews.frame(ref, rev, px, null),
    // The detail's photo, drawn so the region fills the picture. The mock
    // has no full resolution of the capture: the corners' loupe and zoom
    // show its picture.
    region: (ref, _rev, rect, _px, before, view = 'final') =>
      view === 'final'
        ? {
            ...picture(ref, before, true),
            inset: { x: -rect.x / rect.w, y: -rect.y / rect.h, w: 1 / rect.w, h: 1 / rect.h },
          }
        : { src: '' },
    clipMask(ref, _rev, end) {
      const r = resolve(ref);
      const s = r && stats(r.px.seed, r.px.cast, r.edit.lab, r.bw, r.edit.fineTune, r.px.night);
      return s ? clipMaskUrl(r.px.seed, end === 'shadows' ? s.clipLow : s.clipHigh, end) : '';
    },
    // The mock draws every look on the fly.
    thumb: (ref) => picture(ref, null, false),
    // The camera's preview of the negative: the frame at auto, without film type.
    embedded(ref) {
      const path = disk.pathOf(ref.scan);
      const folder = path ? disk.folder(path) : undefined;
      if (!folder) return { src: '' };
      const px = pixels.get(folder.pixels.pixels, folder.file.scan.frames.length, false)[ref.index - 1];
      return px ? { src: photoUrl(folder.pixels.photo, ref.index, 1.5), ...look(px.cast, null, false) } : { src: '' };
    },
    flat: (path) => ({ src: flatPictureUrl(path, portraitFlat(path)) }),
    // A file's thumbnail before import: the camera's view of the negative.
    listed(folder, file) {
      const l = listed();
      const keys = disk.pixelsOf(folder);
      const index = l?.path === folder ? l.files.indexOf(file) + 1 : 0;
      if (!l || !keys || !index) return { src: '' };
      if (file === l.flatField) return { src: FLAT_FIELD_URL };
      return { src: photoUrl(keys.photo, index, 1.5), filter: NEGATIVE_FILTER, tint: NEGATIVE_TINT };
    },
  };

  /** What rendering frame `index` of the scan in `folder` with these settings finds. */
  const render = (folder: string, index: number, edit: FrameEdit, bw: boolean): RenderStats | undefined => {
    const f = disk.folder(folder);
    const px = f && pixels.get(f.pixels.pixels, f.file.scan.frames.length, bw)[index - 1];
    return px && stats(px.seed, px.cast, edit.lab, bw, edit.fineTune, px.night);
  };

  return { previews, render };
}
