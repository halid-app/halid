import { Fragment, useEffect } from 'react';
import { ExportIndicator } from './features/export/ExportIndicator';
import { ExportToast } from './features/export/ExportToast';
import { InfoTipPopover } from './features/app/LabelTip';
import { Toast } from './features/app/Toast';
import { CommandPalette } from './features/app/CommandPalette';
import {
  ConfirmSetupDialog,
  DeleteVariantDialog,
  RemoveDialog,
  PasteDialog,
  QuitDialog,
  UpdateDialog,
  RelinkErrorDialog,
  RelinkNoticeDialog,
  RemoveScanDialog,
  StartOverDialog,
} from './features/app/Dialogs';
import { ExportDialog } from './features/export/ExportDialog';
import { ExportQueue } from './features/export/ExportQueue';
import { FlatFieldGuide } from './features/help/FlatFieldGuide';
import { HelpSheet } from './features/help/HelpSheet';
import { KeymapDialog } from './features/preferences/KeymapDialog';
import { LicencesDialog } from './features/help/LicencesDialog';
import { WhatsNewDialog } from './features/help/WhatsNewDialog';
import { PreferencesSheet } from './features/preferences/PreferencesSheet';
import { SetupLibrary } from './features/import/SetupLibrary';
import { RecipeLibrary } from './features/scan/RecipeLibrary';
import { PresetLibrary } from './features/export/PresetLibrary';
import { ShortcutSheet } from './features/help/ShortcutSheet';
import { WelcomeDialog } from './features/help/WelcomeDialog';
import { SleeveOverlay } from './features/library/SleeveOverlay';
import { listenForClipboard } from './keys/clipboard';
import { listenForKeys } from './keys/dispatcher';
import { ImportPage } from './pages/ImportPage';
import { LibraryPage } from './pages/LibraryPage';
import { RollPage } from './pages/RollPage';
import { ScanPage } from './pages/ScanPage';
import { backend } from './backend';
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
  const failure = useApp((s) => s.failure);
  if (failure)
    return (
      <FailurePage
        failure={failure}
        copyDiagnostics={() => void useApp.getState().copyDiagnostics()}
        quit={() => void backend().platform.quit()}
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
      <HelpSheet />
      <FlatFieldGuide />
      <WelcomeDialog />
      <LicencesDialog />
      <WhatsNewDialog />
      <SetupLibrary />
      <RecipeLibrary />
      <PresetLibrary />
      <ConfirmSetupDialog />
      {hasRolls && (
        <>
          <ExportDialog />
          <DeleteVariantDialog />
          <RemoveDialog />
          <RemoveScanDialog />
          <StartOverDialog />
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
