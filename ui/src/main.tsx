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
import { backend, EngineNotStarted } from './backend';
import { ErrorBoundary } from './features/app/ErrorBoundary';
import { FailurePage } from './pages/FailurePage';
import { useApp } from './store/app';
import { catchFailures } from './store/failure';
import { startSession } from './store/session';

// The real-app tests' plugin (e2e-app/), in their builds only: `vite build --mode e2e`.
if (import.meta.env.MODE === 'e2e') await import('@wdio/tauri-plugin');
const root = createRoot(document.getElementById('root')!);
const message = (e: unknown) => (e instanceof Error ? e.message : String(e));
try {
  await startSession();
  catchFailures(
    (f) => useApp.getState().fail(f),
    (msg) => useApp.getState().toast(msg),
  );
  root.render(
    <StrictMode>
      <ErrorBoundary
        fallback={(m) => (
          <FailurePage
            failure={{ kind: 'crashed', message: m }}
            copyDiagnostics={() => void useApp.getState().copyDiagnostics()}
          />
        )}
      >
        <App />
      </ErrorBoundary>
    </StrictMode>,
  );
  // The GPU self-test, once the app has drawn: previews move to the GPU when it passes (FR-VIEW-05).
  setTimeout(() => void useApp.getState().selfTest(), 0);
} catch (e) {
  // A start that failed has no window to draw in otherwise (NFR-REL-03).
  console.error(e);
  root.render(
    e instanceof EngineNotStarted ? (
      // The backend is there, without its engine: the app quits, and says what it is.
      <FailurePage
        failure={{ kind: 'notStarted', why: e.why }}
        copyDiagnostics={() => void useApp.getState().copyDiagnostics()}
        quit={() => void backend().platform.quit()}
      />
    ) : (
      <FailurePage failure={{ kind: 'start', message: message(e) }} />
    ),
  );
}
