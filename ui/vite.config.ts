import { defineConfig } from 'vitest/config';
import react from '@vitejs/plugin-react';
import tailwindcss from '@tailwindcss/vite';

// The dev server's port: HALID_UI_PORT, or 5173. The e2e tests
// (playwright.config.ts), `just dev`'s window (scripts/tauri.mjs) and the
// design-review scripts follow it, so a worktree on a port of its own tests
// its own code.
export const devPort = Number(process.env.HALID_UI_PORT || 5173);

export default defineConfig({
  plugins: [react(), tailwindcss()],
  // A cache per port: two servers from one checkout don't rebuild each other's dependencies.
  cacheDir: `node_modules/.vite/${devPort}`,
  // Tauri serves the built files; the dev server is also what the
  // screenshot script (scripts/shots.mjs) points at.
  server: { host: '127.0.0.1', port: devPort, strictPort: true },
  clearScreen: false,
  test: {
    environment: 'jsdom',
    include: ['src/**/*.test.ts', 'src/**/*.test.tsx'],
    setupFiles: ['src/test/setup.ts'],
  },
});
