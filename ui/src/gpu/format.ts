// The engine's little-endian GPU formats (halid_core::gpu, §9.4): stages 6–8 as tables, 9–10 as a matrix and an encoding.

/** Anything else is refused. */
const VERSION = 2;

/** Rows top first; a fourth channel unused, as an RGBA texture uploads five times faster than RGB. */
export interface Density {
  width: number;
  height: number;
  channels: 1 | 4;
  data: Float32Array;
}

/** Per channel a table from `d0` in steps of 1/`invStep`, then the matrix and sRGB. */
export interface Look {
  channels: 1 | 3;
  size: number;
  /** One channel, no matrix. */
  mono: boolean;
  matrix: Float32Array;
  ends: Float32Array;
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

/** The contract carries bytes as JSON arrays. */
export const bufferOf = (bytes: readonly number[]): ArrayBuffer => new Uint8Array(bytes).buffer;
