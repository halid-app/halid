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
import { handleKeyDown, handleKeyUp } from './keys/handleKey';
import { ImportPage } from './pages/ImportPage';
import { LibraryPage } from './pages/LibraryPage';
import { RollPage } from './pages/RollPage';
import { ScanPage } from './pages/ScanPage';
import { useApp } from './store/app';

export function App() {
  const screen = useApp((s) => s.screen);
  // Removing every roll leaves nothing for the roll dialogs to show.
  const hasRolls = useApp((s) => s.rolls.length > 0);
  useEffect(() => {
    window.addEventListener('keydown', handleKeyDown);
    window.addEventListener('keyup', handleKeyUp);
    return () => {
      window.removeEventListener('keydown', handleKeyDown);
      window.removeEventListener('keyup', handleKeyUp);
    };
  }, []);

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
