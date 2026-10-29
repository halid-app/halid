import { usePreferenceRows } from '../../controls/live';
import { keyLabel } from '../../keys/describe';
import { show, type HintSpec } from '../../keys/hints';
import { COARSE } from '../../keys/keymap';
import { overlayScopes } from '../../keys/scopes';
import { IDS } from '../../store/dom';
import { SheetDialog } from '../app/SheetDialog';
import { DetailControls } from '../controls/DetailControls';

/** A focused control's keys, as Edit's sidebar has them, and Esc's. */
const HINTS: HintSpec[] = [
  show('control.focusNext', 'move'),
  { keys: ['control.increase', 'control.decrease'], label: 'change' },
  { modifier: COARSE, label: 'coarse' },
  show('control.reset', 'default'),
  show('dialog.close', 'close'),
];

/**
 * Preferences (`Ctrl ,`; FR-DATA-06): the correction keys and what + does,
 * the way to Keys (FR-KEY-06), and the step sizes. The same controls and
 * keys as Edit's sidebar: Tab moves, ↑ ↓ change, ⇧ for coarse, ⌫ for the
 * default, Esc closes.
 */
export function PreferencesSheet() {
  const rows = usePreferenceRows();
  return (
    <SheetDialog
      overlay="prefs"
      title="Preferences"
      aside={<span className="font-mono text-small text-fg-muted">{keyLabel('prefs.open')}</span>}
      closeId={IDS.dialogPrimary.prefs}
      hints={HINTS}
      hintScopes={['controls', ...overlayScopes('prefs')]}
      // The first control takes focus, so its keys work at once.
      focusSelector="[data-ctl]"
      component="PreferencesSheet"
      screenLabel="Preferences"
      className="w-[620px]"
    >
      <div className="min-h-0 overflow-auto px-[25px] pt-4 pb-5">
        <DetailControls rows={rows} labelWidth={150} />
      </div>
    </SheetDialog>
  );
}
