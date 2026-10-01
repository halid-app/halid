// The mock's renders: placeholder photos with a faked look, and generated
// histograms. They read the frames' settings from the mock disk, as the app's
// renderer reads them from the engine.
import type { FormatInfo, FrameEdit, RenderStats } from '../contract.gen';
import type { FrameRef, Picture, Previews } from '../previews';
import { look, mockPixels, photoUrl, stats, type MockPixels } from '../../mock/preview';
import type { MockDisk, ScanFolder } from './disk';

/** The frame aspect of a format, from the core's catalog. */
export type Aspects = (format: FormatInfo['format']) => number;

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
    frame: (ref, _rev, size, before) => picture(ref, before, size === 'detail'),
    thumb: (ref) => picture(ref, false, false),
    incoming(path, index) {
      const sample = disk.sample(path);
      if (!sample) return { src: '' };
      const frames = sample.listing.files.length - (sample.listing.flatField ? 1 : 0);
      const px = pixels.get(sample.pixels.pixels, frames, false)[index - 1];
      return { src: photoUrl(sample.pixels.photo, index, 1.5), ...look(px.cast, null, false) };
    },
  };

  /** What rendering a frame at its current settings finds. */
  const render = (ref: FrameRef): RenderStats | undefined => {
    const r = resolve(ref);
    return r && stats(r.px.seed, r.px.cast, r.edit.lab, r.bw);
  };

  return { previews, render };
}
