// What GPU previews are sent (§9.4), read from the engine's little-endian
// formats (halid_core::gpu): a frame's stage 5 density, and its look, stages
// 6–8 baked into tables and stages 9–10 as a matrix and an encoding.

/** The formats' version: anything else is refused. */
const VERSION = 2;

/**
 * A frame's stage 5 density, rows top first: RGB and a fourth channel
 * that's unused, as an RGBA texture uploads five times faster than an RGB
 * one (#84); or one channel for B&W.
 */
export interface Density {
  width: number;
  height: number;
  channels: 1 | 4;
  data: Float32Array;
}

/** A look: per channel a table from `d0` in steps of 1/`invStep`, then the matrix and sRGB. */
export interface Look {
  channels: 1 | 3;
  /** Entries per table. */
  size: number;
  /** B&W: one channel, no matrix. */
  mono: boolean;
  /** Row-major 3 × 3. */
  matrix: Float32Array;
  /** Per channel: `d0`, `invStep`. */
  ends: Float32Array;
  /** `channels` tables of `size`, one after the other. */
  tables: Float32Array;
}

export class FormatError extends Error {}

function header(buf: ArrayBuffer, magic: string, words: number): Uint32Array {
  if (buf.byteLength < 4 + words * 4) throw new FormatError(`too short for ${magic}`);
  const found = new TextDecoder().decode(new Uint8Array(buf, 0, 4));
  if (found !== magic) throw new FormatError(`not ${magic}: ${found}`);
  const h = new Uint32Array(buf.slice(4, 4 + words * 4));
  if (h[0] !== VERSION) throw new FormatError(`${magic} version ${h[0]}`);
  return h;
}

const channelsOf = (n: number): 1 | 3 => {
  if (n !== 1 && n !== 3) throw new FormatError(`${n} channels`);
  return n;
};

/** `FCDN`: version, width, height, channels; then the values. */
export function decodeDensity(buf: ArrayBuffer): Density {
  const [, width, height, channels] = header(buf, 'FCDN', 4);
  if (channels !== 1 && channels !== 4) throw new FormatError(`${channels} channels`);
  const count = width * height * channels;
  if (buf.byteLength !== 20 + count * 4) throw new FormatError('FCDN size');
  return { width, height, channels, data: new Float32Array(buf, 20, count) };
}

/** `FCLK`: version, channels, size, space, mono; the matrix; each channel's ends; the tables. */
export function decodeLook(buf: ArrayBuffer): Look {
  const [, n, size, space, mono] = header(buf, 'FCLK', 5);
  const channels = channelsOf(n);
  // Previews are sRGB.
  if (space !== 0) throw new FormatError(`output space ${space}`);
  const tablesAt = 60 + channels * 8;
  if (buf.byteLength !== tablesAt + channels * size * 4) throw new FormatError('FCLK size');
  return {
    channels,
    size,
    mono: mono !== 0,
    matrix: new Float32Array(buf, 24, 9),
    ends: new Float32Array(buf, 60, channels * 2),
    tables: new Float32Array(buf, tablesAt, channels * size),
  };
}

/** Bytes as the contract carries them (JSON arrays), as a buffer. */
export const bufferOf = (bytes: readonly number[]): ArrayBuffer => new Uint8Array(bytes).buffer;
