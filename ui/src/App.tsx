import { Fragment, useEffect } from 'react';
import { CommandPalette } from './features/app/CommandPalette';
import { InfoTipPopover } from './features/app/LabelTip';
import { QuitDialog } from './features/app/QuitDialog';
import { Toast } from './features/app/Toast';
import { ExportDialog } from './features/export/ExportDialog';
import { ExportIndicator } from './features/export/ExportIndicator';
import { ExportQueue } from './features/export/ExportQueue';
import { ExportToast } from './features/export/ExportToast';
import { PresetLibrary } from './features/export/PresetLibrary';
import { FlatFieldGuide } from './features/help/FlatFieldGuide';
import { HelpSheet } from './features/help/HelpSheet';
import { LicencesDialog } from './features/help/LicencesDialog';
import { ShortcutSheet } from './features/help/ShortcutSheet';
import { UpdateDialog } from './features/help/UpdateDialog';
import { WelcomeDialog } from './features/help/WelcomeDialog';
import { WhatsNewDialog } from './features/help/WhatsNewDialog';
import { ConfirmSetupDialog } from './features/import/ConfirmSetupDialog';
import { FolderSettingsDialog } from './features/import/FolderSettings';
import { NewerSetupDialog } from './features/import/NewerSetupDialog';
import { SetupLibrary } from './features/import/SetupLibrary';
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
import { runCommand } from './commands';
import { listenForClipboard } from './keys/clipboard';
import { listenForContextMenu } from './keys/contextMenu';
import { listenForKeys } from './keys/dispatcher';
import { ImportPage } from './pages/ImportPage';
import { LibraryPage } from './pages/LibraryPage';
import { RollPage } from './pages/RollPage';
import { ScanPage } from './pages/ScanPage';
import { FailurePage } from './pages/FailurePage';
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
  useEffect(() => listenForContextMenu(), []);
  const failure = useApp((s) => s.failure);
  if (failure)
    return (
      <FailurePage
        failure={failure}
        copyDiagnostics={() => runCommand('app.copyDiagnostics')}
        quit={() => runCommand('app.quit')}
      />
    );

  return (
    <Fragment key={keys}>
      <div data-component="AppShell" className="fixed inset-0 bg-app font-sans text-body text-fg">
        {screen === 'library' && <LibraryPage />}
        {screen === 'roll' && <RollPage />}
        {screen === 'import' && <ImportPage />}
        {(screen === 'scan' || screen === 'detail') && <ScanPage />}
        {screen === 'library' && <SleeveOverlay />}
        {/* Over the right end of the key-hint line, on every page but import's. */}
        {screen !== 'import' && <ExportIndicator />}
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
      <CommandPalette />
      <ExportQueue />
      <QuitDialog />
      <UpdateDialog />
      <Toast />
      <ExportToast />
      <InfoTipPopover />
    </Fragment>
  );
}
