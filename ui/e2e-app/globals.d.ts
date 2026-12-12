// What the real-app tests reach in the page, declared once.
type GpuDraw = { ref: { scan: string; variant: string; frame: string }; rev: number };

declare global {
  interface Window {
    /** Tauri's IPC, which the UI's own calls go through. */
    __TAURI_INTERNALS__: { invoke(cmd: string, args?: unknown, options?: unknown): Promise<unknown> };
    /** The e2e builds' look at the GPU frame (`src/gpu/frame.ts`). */
    halidGpu: {
      readBack(): { draw: GpuDraw; pixels: Uint8Array } | null;
      drawnRev(): number;
      densitySize(): [number, number];
      drawnSharp(): boolean;
      sharpFrames(): string[];
    };
  }
}

export {};
