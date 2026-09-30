import type { FormatKey, Roll } from './types';

export interface FormatSpec {
  /** Frames per strip, as cut for a sleeve (SPEC §5.1). */
  per: number;
  /** Frame aspect ratio, width / height. */
  ar: number;
  /** Sprocket holes (35mm) or a plain edge (120). */
  sp: boolean;
  label: string;
  short: string;
}

export const FORMATS: Record<FormatKey, FormatSpec> = {
  '35mm': { per: 6, ar: 1.5, sp: true, label: '35mm', short: '35mm' },
  half: { per: 12, ar: 0.75, sp: true, label: '35mm half-frame', short: 'Half' },
  '6x45': { per: 4, ar: 0.74, sp: false, label: '120 · 6×4.5', short: '6×4.5' },
  '6x6': { per: 3, ar: 1, sp: false, label: '120 · 6×6', short: '6×6' },
  '6x7': { per: 3, ar: 1.24, sp: false, label: '120 · 6×7', short: '6×7' },
  '6x9': { per: 2, ar: 1.5, sp: false, label: '120 · 6×9', short: '6×9' },
};

export const FORMAT_KEYS = Object.keys(FORMATS) as FormatKey[];

export const fmt = (r: Pick<Roll, 'format'>): FormatSpec => FORMATS[r.format] ?? FORMATS['35mm'];

/** 35mm and half-frame count as "35mm" in the library filter; the rest are 120. */
export const is35 = (r: Pick<Roll, 'format'>) => r.format === '35mm' || r.format === 'half';
