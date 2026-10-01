import { useEffect } from 'react';
import { Toast } from './components/molecules';
import {
  CommandPalette,
  DeleteVariantDialog,
  ExportDialog,
  RemoveDialog,
  ShortcutSheet,
  SleeveOverlay,
} from './components/organisms';
import { listenForKeys } from './keys/dispatcher';
import { ImportPage } from './pages/ImportPage';
import { LibraryPage } from './pages/LibraryPage';
import { RollPage } from './pages/RollPage';
import { ScanPage } from './pages/ScanPage';
import { useApp } from './store/app';
import { useData } from './store/data';

export function App() {
  const screen = useApp((s) => s.screen);
  // Removing every roll leaves nothing for the roll dialogs to show.
  const hasRolls = useData((d) => d.order.length > 0);
  useEffect(() => listenForKeys(), []);

  return (
    <>
      <div data-component="AppShell" className="fixed inset-0 bg-app font-sans text-body text-fg">
        {screen === 'library' && <LibraryPage />}
        {screen === 'roll' && <RollPage />}
        {screen === 'import' && <ImportPage />}
        {(screen === 'scan' || screen === 'detail') && <ScanPage />}
        {screen === 'library' && <SleeveOverlay />}
      </div>
      <ShortcutSheet />
      {hasRolls && (
        <>
          <ExportDialog />
          <DeleteVariantDialog />
          <RemoveDialog />
          <CommandPalette />
        </>
      )}
      <Toast />
    </>
  );
}
