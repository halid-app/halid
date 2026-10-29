// Stages 6–10 in WebGL2 (FR-VIEW-05, §9.4), from a frame's stage 5 density
// and its look, as the CPU runs them (halid_core::render), so its pixels can
// be judged against the CPU's. Two passes:
//   1. the frame at the density's size into an 8-bit framebuffer: what the
//      self-test and the parity tests read back;
//   2. that, filtered, onto the canvas at whatever size it is shown.
import type { Density, Look } from './format';

/** No WebGL2, or no renderer could be made on it. */
class GpuUnavailable extends Error {}

// One triangle over the whole viewport; `uv` is 0–1 across it.
const VERTEX = `#version 300 es
out vec2 uv;
void main() {
  vec2 p = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2));
  uv = p;
  gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0);
}`;

// Pass 1: each output pixel from its density pixel, row 0 the top. The
// tables are read as ChannelLut::eval reads them; the matrix and the sRGB
// encoding as OutputTransform::apply_rgb (B&W: no matrix).
const PROCESS = `#version 300 es
precision highp float;
precision highp int;
precision highp sampler2D;
uniform sampler2D uDensity;
uniform sampler2D uTables;
uniform vec2 uEnds[3];
uniform int uSize;
uniform mat3 uMatrix;
uniform bool uMono;
out vec4 outColor;

float table(int c, float d) {
  int last = uSize - 1;
  float t = (d - uEnds[c].x) * uEnds[c].y;
  if (isnan(t) || t <= 0.0) return texelFetch(uTables, ivec2(0, c), 0).r;
  if (t >= float(last)) return texelFetch(uTables, ivec2(last, c), 0).r;
  int i = int(t);
  float f = t - float(i);
  float a = texelFetch(uTables, ivec2(i, c), 0).r;
  float b = texelFetch(uTables, ivec2(i + 1, c), 0).r;
  return a + (b - a) * f;
}

float encode(float v) {
  v = clamp(v, 0.0, 1.0);
  // As OutputSpace::encode writes it: 1 stays 1.
  return v <= 0.0031308 ? 12.92 * v : 1.0 + 1.055 * (pow(v, 1.0 / 2.4) - 1.0);
}

void main() {
  vec3 d = texelFetch(uDensity, ivec2(gl_FragCoord.xy), 0).rgb;
  if (uMono) {
    outColor = vec4(vec3(encode(table(0, d.r))), 1.0);
  } else {
    vec3 rgb = uMatrix * vec3(table(0, d.r), table(1, d.g), table(2, d.b));
    outColor = vec4(encode(rgb.r), encode(rgb.g), encode(rgb.b), 1.0);
  }
}`;

// Pass 2: the frame onto the canvas, its top at the top.
const PRESENT = `#version 300 es
precision highp float;
uniform sampler2D uFrame;
in vec2 uv;
out vec4 outColor;
void main() {
  outColor = texture(uFrame, vec2(uv.x, 1.0 - uv.y));
}`;

function compile(gl: WebGL2RenderingContext, fragment: string): WebGLProgram {
  const program = gl.createProgram();
  for (const [type, source] of [
    [gl.VERTEX_SHADER, VERTEX],
    [gl.FRAGMENT_SHADER, fragment],
  ] as const) {
    const shader = gl.createShader(type);
    if (!shader) throw new GpuUnavailable('no shader could be made');
    gl.shaderSource(shader, source);
    gl.compileShader(shader);
    if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS))
      throw new GpuUnavailable(`a shader didn’t compile: ${gl.getShaderInfoLog(shader) ?? ''}`.trim());
    gl.attachShader(program, shader);
  }
  gl.linkProgram(program);
  if (!gl.getProgramParameter(program, gl.LINK_STATUS))
    throw new GpuUnavailable(`the shaders didn’t link: ${gl.getProgramInfoLog(program) ?? ''}`.trim());
  return program;
}

type Locations<N extends string> = Record<N, WebGLUniformLocation | null>;

/** A program's uniforms, looked up once. */
function locations<N extends string>(gl: WebGL2RenderingContext, program: WebGLProgram, names: readonly N[]) {
  return Object.fromEntries(names.map((n) => [n, gl.getUniformLocation(program, n)])) as Locations<N>;
}

/** Point a program's samplers at texture units 0, 1, …, in this order. */
function units(gl: WebGL2RenderingContext, program: WebGLProgram, samplers: readonly string[]) {
  gl.useProgram(program);
  samplers.forEach((name, i) => gl.uniform1i(gl.getUniformLocation(program, name), i));
}

export class Renderer {
  private readonly gl: WebGL2RenderingContext;
  private readonly process: WebGLProgram;
  private readonly present: WebGLProgram;
  /** The look's uniforms in `process`. */
  private readonly look: Locations<'uEnds' | 'uSize' | 'uMatrix' | 'uMono'>;
  private readonly density: WebGLTexture;
  private readonly tables: WebGLTexture;
  private readonly frame: WebGLTexture;
  private readonly framebuffer: WebGLFramebuffer;
  private size = { width: 0, height: 0 };
  private lost: (() => void) | null = null;
  private readonly onLost = (e: Event) => {
    e.preventDefault();
    this.lost?.();
  };

  constructor(readonly canvas: HTMLCanvasElement) {
    const gl = canvas.getContext('webgl2', {
      alpha: false,
      antialias: false,
      depth: false,
      stencil: false,
      premultipliedAlpha: false,
      powerPreference: 'high-performance',
    });
    if (!gl) throw new GpuUnavailable('WebGL2 isn’t available');
    this.gl = gl;
    this.process = compile(gl, PROCESS);
    this.present = compile(gl, PRESENT);
    // Once: a program keeps its uniforms, and a lost context gets a new Renderer (gpu/frame.ts).
    units(gl, this.process, ['uDensity', 'uTables']);
    units(gl, this.present, ['uFrame']);
    this.look = locations(gl, this.process, ['uEnds', 'uSize', 'uMatrix', 'uMono']);
    const texture = (filter: number) => {
      const t = gl.createTexture();
      gl.bindTexture(gl.TEXTURE_2D, t);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, filter);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, filter === gl.NEAREST ? gl.NEAREST : gl.LINEAR);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
      return t;
    };
    this.density = texture(gl.NEAREST);
    this.tables = texture(gl.NEAREST);
    // Mipmapped, so a frame shown smaller than it is stays smooth.
    this.frame = texture(gl.LINEAR_MIPMAP_LINEAR);
    this.framebuffer = gl.createFramebuffer();
    gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
    gl.pixelStorei(gl.PACK_ALIGNMENT, 1);
    canvas.addEventListener('webglcontextlost', this.onLost);
  }

  /** The GPU's name, as the self-test reports it. */
  get name(): string {
    const gl = this.gl;
    const info = gl.getExtension('WEBGL_debug_renderer_info');
    return String(gl.getParameter(info ? info.UNMASKED_RENDERER_WEBGL : gl.RENDERER));
  }

  /** Called once if the context is lost. */
  set whenLost(f: (() => void) | null) {
    this.lost = f;
  }

  /** A frame's density; the framebuffer follows its size. */
  setDensity(d: Density) {
    const gl = this.gl;
    gl.bindTexture(gl.TEXTURE_2D, this.density);
    const [inner, format] = d.channels === 4 ? [gl.RGBA32F, gl.RGBA] : [gl.R32F, gl.RED];
    gl.texImage2D(gl.TEXTURE_2D, 0, inner, d.width, d.height, 0, format, gl.FLOAT, d.data);
    if (d.width !== this.size.width || d.height !== this.size.height) {
      this.size = { width: d.width, height: d.height };
      gl.bindTexture(gl.TEXTURE_2D, this.frame);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, d.width, d.height, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
      gl.bindFramebuffer(gl.FRAMEBUFFER, this.framebuffer);
      gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, this.frame, 0);
      if (gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE)
        throw new GpuUnavailable('no framebuffer for the frame');
    }
  }

  /** A look: its tables, one row per channel, and its transform. */
  setLook(l: Look) {
    const gl = this.gl;
    if (l.size > gl.getParameter(gl.MAX_TEXTURE_SIZE)) throw new GpuUnavailable('the tables are too large');
    gl.bindTexture(gl.TEXTURE_2D, this.tables);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.R32F, l.size, l.channels, 0, gl.RED, gl.FLOAT, l.tables);
    gl.useProgram(this.process);
    const ends = new Float32Array(6);
    ends.set(l.ends);
    gl.uniform2fv(this.look.uEnds, ends);
    gl.uniform1i(this.look.uSize, l.size);
    // Row-major, so transposed into GLSL's columns.
    gl.uniformMatrix3fv(this.look.uMatrix, true, l.matrix);
    gl.uniform1i(this.look.uMono, l.mono ? 1 : 0);
  }

  /** Pass 1: the frame into the framebuffer. */
  render() {
    const gl = this.gl;
    gl.bindFramebuffer(gl.FRAMEBUFFER, this.framebuffer);
    gl.viewport(0, 0, this.size.width, this.size.height);
    gl.useProgram(this.process);
    this.bind(this.density, this.tables);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
    this.bind(this.frame);
    gl.generateMipmap(gl.TEXTURE_2D);
  }

  /** Pass 2: the frame onto the canvas, at its backing size. */
  show(width: number, height: number) {
    const gl = this.gl;
    if (this.canvas.width !== width || this.canvas.height !== height) Object.assign(this.canvas, { width, height });
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    gl.viewport(0, 0, width, height);
    gl.useProgram(this.present);
    this.bind(this.frame);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
  }

  /** Textures on units 0, 1, …, as the programs' samplers read them; the last unit stays active. */
  private bind(...textures: WebGLTexture[]) {
    const gl = this.gl;
    textures.forEach((t, i) => {
      gl.activeTexture(gl.TEXTURE0 + i);
      gl.bindTexture(gl.TEXTURE_2D, t);
    });
  }

  /** The framebuffer's pixels, 8-bit RGBA, rows top first. Waits for the GPU. */
  readPixels(): Uint8Array {
    const gl = this.gl;
    const { width, height } = this.size;
    const out = new Uint8Array(width * height * 4);
    gl.bindFramebuffer(gl.FRAMEBUFFER, this.framebuffer);
    gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, out);
    return out;
  }

  /** Wait until the GPU has drawn what it was given. */
  sync() {
    const gl = this.gl;
    gl.bindFramebuffer(gl.FRAMEBUFFER, this.framebuffer);
    gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array(4));
  }

  /** Free the context, without calling it lost. */
  dispose() {
    this.canvas.removeEventListener('webglcontextlost', this.onLost);
    this.gl.getExtension('WEBGL_lose_context')?.loseContext();
  }
}
