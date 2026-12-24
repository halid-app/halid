import { useEffect } from 'react';
import { CommandPalette } from './features/app/CommandPalette';
import { InfoTipPopover } from './features/app/LabelTip';
import { QuitDialog } from './features/app/QuitDialog';
import { ExportDialog } from './features/export/ExportDialog';
import { ExportQueue } from './features/export/ExportQueue';
import { ExportToast } from './features/export/ExportToast';
import { PresetLibrary } from './features/export/PresetLibrary';
import { FlatFieldGuide } from './features/help/FlatFieldGuide';
import { HelpSheet } from './features/help/HelpSheet';
import { LicencesDialog } from './features/help/LicencesDialog';
import { ShortcutSheet } from './features/help/ShortcutSheet';
import { UpdateDialog } from './features/help/UpdateDialog';
import { UpdateToast } from './features/help/UpdateToast';
import { WelcomeDialog } from './features/help/WelcomeDialog';
import { WhatsNewDialog } from './features/help/WhatsNewDialog';
import { ConfirmSetupDialog } from './features/import/ConfirmSetupDialog';
import { FolderSettingsDialog } from './features/import/FolderSettings';
import { NewerSetupDialog } from './features/import/NewerSetupDialog';
import { SetupLibrary } from './features/import/SetupLibrary';
import { FindScansDialog } from './features/library/FindScansDialog';
import { ChangedElsewhereDialog } from './features/app/ChangedElsewhereDialog';
import { RelinkErrorDialog, RelinkNoticeDialog } from './features/library/RelinkDialogs';
import { RemoveDialog } from './features/library/RemoveDialog';
import { SleeveOverlay } from './features/library/SleeveOverlay';
import { KeymapDialog } from './features/preferences/KeymapDialog';
import { ReplaceKeysDialog } from './features/preferences/ReplaceKeysDialog';
import { PreferencesSheet } from './features/preferences/PreferencesSheet';
import { DeleteVariantDialog } from './features/roll/DeleteVariantDialog';
import { RemoveScanDialog } from './features/roll/RemoveScanDialog';
import { BringBackDialog } from './features/roll/BringBackDialog';
import { StartOverDialog } from './features/roll/StartOverDialog';
import { PasteDialog } from './features/scan/PasteDialog';
import { RecipeLibrary } from './features/scan/RecipeLibrary';
import { listenForCarriedClicks } from './keys/carriedClicks';
import { listenForClipboard } from './keys/clipboard';
import { listenForContextMenu } from './keys/contextMenu';
import { listenForKeys } from './keys/dispatcher';
import { useKeymap } from './keys/keymap';
import { ImportPage } from './pages/ImportPage';
import { LibraryPage } from './pages/LibraryPage';
import { RollPage } from './pages/RollPage';
import { ScanPage } from './pages/ScanPage';
import { FailurePage } from './pages/FailurePage';
import { useApp } from './store/app';
import { useData } from './store/data';
import { Toasts } from './ui';

export function App() {
  const screen = useApp((s) => s.screen);
  // Removing every roll leaves nothing for the roll dialogs to show.
  const hasRolls = useData((d) => d.order.length > 0);
  // Key labels come from the key map as components render: a new preset or key renders them all again, focus kept.
  useKeymap();
  useEffect(() => listenForKeys(), []);
  useEffect(() => listenForClipboard(), []);
  useEffect(() => listenForContextMenu(), []);
  useEffect(() => listenForCarriedClicks(() => useApp.getState().screen), []);
  const failure = useApp((s) => s.failure);
  if (failure) return <FailurePage failure={failure} keys />;

  return (
    <>
      <div data-component="AppShell" className="absolute inset-0 bg-app font-sans text-body text-fg">
        {screen === 'library' && <LibraryPage />}
        {screen === 'roll' && <RollPage />}
        {screen === 'import' && <ImportPage />}
        {(screen === 'scan' || screen === 'detail') && <ScanPage />}
        {screen === 'library' && <SleeveOverlay />}
      </div>
      <ShortcutSheet />
      <PreferencesSheet />
      <KeymapDialog />
      <ReplaceKeysDialog />
      <HelpSheet />
      <FlatFieldGuide />
      <WelcomeDialog />
      <LicencesDialog />
      <WhatsNewDialog />
      <SetupLibrary />
      <RecipeLibrary />
      <PresetLibrary />
      <ConfirmSetupDialog />
      <FolderSettingsDialog />
      <NewerSetupDialog />
      {hasRolls && (
        <>
          <ExportDialog />
          <DeleteVariantDialog />
          <RemoveDialog />
          <RemoveScanDialog />
          <StartOverDialog />
          <BringBackDialog />
          <RelinkNoticeDialog />
          <RelinkErrorDialog />
          <PasteDialog />
        </>
      )}
      {/* Import, Preferences and Help need no roll: an empty library has the palette too. */}
      <FindScansDialog />
      <ChangedElsewhereDialog />
      <CommandPalette />
      <ExportQueue />
      <QuitDialog />
      <UpdateDialog />
      <Toasts>
        <UpdateToast />
        <ExportToast />
      </Toasts>
      <InfoTipPopover />
    </>
  );
}
