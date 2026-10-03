// The mock's renders: placeholder photos with a faked look, and generated
// histograms. They read the frames' settings from the mock disk, as the app's
// renderer reads them from the engine.
import type { FormatInfo, FrameEdit, RenderStats } from '../contract.gen';
import type { FrameRef, Picture, Previews } from '../previews';
import { look, mockPixels, photoUrl, stats, type MockPixels } from '../../mock/preview';
import type { MockDisk, ScanFolder } from './disk';

/** The frame aspect of a format, from the core's catalog. */
export type Aspects = (format: FormatInfo['format']) => number;

/** A C-41 negative's orange mask, multiplied over the mock's inverted photo. */
const NEGATIVE_TINT = 'rgb(232,150,92)';

export class MockPixelsCache {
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

export function mockRenderer(disk: MockDisk, aspects: Aspects) {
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

  const picture = (ref: FrameRef, before: boolean, big: boolean): Picture => {
    const r = resolve(ref);
    if (!r) return { src: '' };
    const aspect = aspects(r.folder.file.roll.format);
    return {
      src: photoUrl(r.folder.pixels.photo, ref.index, aspect, big),
      ...look(r.px.cast, before ? null : r.edit.lab, r.bw),
    };
  };

  const previews: Previews = {
    frame: (ref, _rev, size, before, view = 'final') => {
      const p = picture(ref, before, size === 'detail');
      // The mock's capture is its photo: as a negative, turned round and orange.
      return view === 'negative' ? { src: p.src, filter: 'invert(1) contrast(0.8)', tint: NEGATIVE_TINT } : p;
    },
    // The mock draws every look on the fly.
    thumb: (ref) => picture(ref, false, false),
    // The camera's preview of the negative: the frame at auto, without film type.
    embedded(ref) {
      const path = disk.pathOf(ref.scan);
      const folder = path ? disk.folder(path) : undefined;
      if (!folder) return { src: '' };
      const px = pixels.get(folder.pixels.pixels, folder.file.scan.frames.length, false)[ref.index - 1];
      return px ? { src: photoUrl(folder.pixels.photo, ref.index, 1.5), ...look(px.cast, null, false) } : { src: '' };
    },
  };

  /** What rendering frame `index` of the scan in `folder` with these settings finds. */
  const render = (folder: string, index: number, edit: FrameEdit, bw: boolean): RenderStats | undefined => {
    const f = disk.folder(folder);
    const px = f && pixels.get(f.pixels.pixels, f.file.scan.frames.length, bw)[index - 1];
    return px && stats(px.seed, px.cast, edit.lab, bw, edit.fineTune);
  };

  return { previews, render };
}
