// Film formats as the UI shows them. What a format means (frames per strip,
// aspect, sprockets) comes from the backend's catalog; the labels are here.
import type { FilmSize, Format, FormatInfo } from '../backend/contract.gen';
import { useData } from '../store/data';

/** The named formats, as opposed to `{ other: n }`. */
export type NamedFormat = Exclude<Format, { other: number }>;

const LABELS = {
  '35mm': { label: '35mm', short: '35mm' },
  'half-frame': { label: '35mm half-frame', short: 'Half' },
  '6x4.5': { label: '120 · 6×4.5', short: '6×4.5' },
  '6x6': { label: '120 · 6×6', short: '6×6' },
  '6x7': { label: '120 · 6×7', short: '6×7' },
  '6x9': { label: '120 · 6×9', short: '6×9' },
} as const satisfies Record<NamedFormat, { label: string; short: string }>;

export interface FormatSpec {
  /** Frames per strip, as cut for a sleeve (SPEC §5.1). */
  per: number;
  /** Frame aspect ratio, width / height. */
  ar: number;
  /** Sprocket holes (35mm) or a plain edge (120). */
  sp: boolean;
  /** The film it's shot on: the library's Format filter. */
  film: FilmSize | null;
  label: string;
  short: string;
}

const isNamed = (f: Format): f is NamedFormat => typeof f === 'string';

const spec = (info: FormatInfo): FormatSpec => {
  const f = info.format;
  const text = isNamed(f) ? LABELS[f] : { label: `${f.other} frames per strip`, short: `${f.other}/strip` };
  return { per: info.framesPerStrip, ar: info.aspect ?? 1.5, sp: info.sprockets, film: info.filmSize, ...text };
};

/** What a roll's format means for how its film is drawn. */
export function fmt(format: Format): FormatSpec {
  const info = useData.getState().catalog.formats.find((i) => JSON.stringify(i.format) === JSON.stringify(format));
  return spec(
    info ?? {
      format,
      framesPerStrip: isNamed(format) ? 6 : format.other,
      filmSize: null,
      aspect: null,
      sprockets: false,
    },
  );
}

/** The named formats in the catalog's order, for the format switch. */
export const formatOptions = () =>
  useData
    .getState()
    .catalog.formats.map((i) => i.format)
    .filter(isNamed)
    .map((f) => ({ value: f, label: LABELS[f].short }));
