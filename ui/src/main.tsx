import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
// Bundled fonts: the app runs offline (NFR-PRIV-01), so no Google Fonts.
import '@fontsource/ibm-plex-sans/400.css';
import '@fontsource/ibm-plex-sans/400-italic.css';
import '@fontsource/ibm-plex-sans/500.css';
import '@fontsource/ibm-plex-sans/600.css';
import '@fontsource/ibm-plex-mono/400.css';
import '@fontsource/ibm-plex-mono/500.css';
import '@fontsource/ibm-plex-mono/600.css';
import './styles/index.css';
import { App } from './App';
import { useApp } from './store/app';
import { startSession } from './store/session';

// The real-app tests' plugin (e2e-app/), in their builds only: `vite build --mode e2e`.
if (import.meta.env.MODE === 'e2e') await import('@wdio/tauri-plugin');
await startSession();
createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
// The GPU self-test, once the app has drawn: previews move to the GPU when it passes (FR-VIEW-05).
setTimeout(() => void useApp.getState().selfTest(), 0);
