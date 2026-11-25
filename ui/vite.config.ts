import { defineConfig } from 'vitest/config';
import react from '@vitejs/plugin-react';
import tailwindcss from '@tailwindcss/vite';

// The e2e tests and the scripts follow it, so a worktree on a port of its own tests its own code.
export const devPort = Number(process.env.HALID_UI_PORT || 5173);

export default defineConfig({
  plugins: [react(), tailwindcss()],
  // A cache per port: two servers from one checkout don't rebuild each other's dependencies.
  cacheDir: `node_modules/.vite/${devPort}`,
  server: { host: '127.0.0.1', port: devPort, strictPort: true },
  clearScreen: false,
  test: {
    environment: 'jsdom',
    include: ['src/**/*.test.ts', 'src/**/*.test.tsx'],
    setupFiles: ['src/test/setup.ts'],
  },
});
