import { Fragment, useEffect } from 'react';
import { ExportIndicator, ExportToast, InfoTipPopover, Toast } from './components/molecules';
import {
  CommandPalette,
  ConfirmSetupDialog,
  DeleteVariantDialog,
  ExportDialog,
  ExportQueue,
  FlatFieldGuide,
  HelpSheet,
  KeymapDialog,
  LicencesDialog,
  WhatsNewDialog,
  PreferencesSheet,
  SetupLibrary,
  RecipeLibrary,
  PresetLibrary,
  RemoveDialog,
  PasteDialog,
  QuitDialog,
  UpdateDialog,
  RelinkErrorDialog,
  RelinkNoticeDialog,
  RemoveScanDialog,
  StartOverDialog,
  ShortcutSheet,
  WelcomeDialog,
  SleeveOverlay,
} from './components/organisms';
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
