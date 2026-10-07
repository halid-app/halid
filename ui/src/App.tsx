import { Fragment, useEffect } from 'react';
import { InfoTipPopover, Toast } from './components/molecules';
import {
  CommandPalette,
  ConfirmSetupDialog,
  DeleteVariantDialog,
  ExportDialog,
  PreferencesSheet,
  SetupLibrary,
  RemoveDialog,
  PasteDialog,
  RelinkErrorDialog,
  RelinkNoticeDialog,
  RemoveScanDialog,
  ShortcutSheet,
  SleeveOverlay,
} from './components/organisms';
import { listenForClipboard } from './keys/clipboard';
import { listenForKeys } from './keys/dispatcher';
import { ImportPage } from './pages/ImportPage';
import { LibraryPage } from './pages/LibraryPage';
import { RollPage } from './pages/RollPage';
import { ScanPage } from './pages/ScanPage';
import { useApp } from './store/app';
import { preferences, useData } from './store/data';

export function App() {
  const screen = useApp((s) => s.screen);
  // Removing every roll leaves nothing for the roll dialogs to show.
  const hasRolls = useData((d) => d.order.length > 0);
  // Key labels come from the key map as components render: a new preset renders them all again.
  const keys = useData((d) => preferences(d).keys);
  useEffect(() => listenForKeys(), []);
  useEffect(() => listenForClipboard(), []);

  return (
    <Fragment key={keys}>
      <div data-component="AppShell" className="fixed inset-0 bg-app font-sans text-body text-fg">
        {screen === 'library' && <LibraryPage />}
        {screen === 'roll' && <RollPage />}
        {screen === 'import' && <ImportPage />}
        {(screen === 'scan' || screen === 'detail') && <ScanPage />}
        {screen === 'library' && <SleeveOverlay />}
      </div>
      <ShortcutSheet />
      <PreferencesSheet />
      <SetupLibrary />
      <ConfirmSetupDialog />
      {hasRolls && (
        <>
          <ExportDialog />
          <DeleteVariantDialog />
          <RemoveDialog />
          <RemoveScanDialog />
          <RelinkNoticeDialog />
          <RelinkErrorDialog />
          <PasteDialog />
          <CommandPalette />
        </>
      )}
      <Toast />
      <InfoTipPopover />
    </Fragment>
  );
}
