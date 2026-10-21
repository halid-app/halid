import { runCommand } from '../../commands';
import { usePreferenceRows } from '../../controls/live';
import { controlKeys, keyLabel } from '../../keys/describe';
import { useApp } from '../../store/app';
import { preferences, useData } from '../../store/data';
import { IDS } from '../../store/dom';
import { Button } from '../atoms';
import { DetailControls } from './DetailControls';
import { DialogShell } from './Dialog';

/**
 * Preferences (`Ctrl ,`; FR-DATA-06): the correction keys and what + does,
 * the step sizes, and the way to Keys (FR-KEY-06). The same controls and keys as Edit's sidebar: Tab
 * moves, ↑ ↓ change, ⇧ for coarse, ⌫ for the default, Esc closes.
 */
export function PreferencesSheet() {
  const open = useApp((s) => s.overlay === 'prefs');
  const rows = usePreferenceRows();
  const keys = controlKeys();
  const close = () => runCommand('dialog.close');
  const changed = useData((s) => s.keymap.filter((o) => o.preset === preferences(s).keys).length);
  return (
    <DialogShell
      open={open}
      onClose={close}
      title="Preferences"
      // The first control takes focus, so its keys work at once.
      focusId={IDS.dialogPrimary.prefs}
      focusSelector="[data-ctl]"
      component="PreferencesSheet"
      screenLabel="Preferences"
      className="flex max-h-[calc(100vh-64px)] w-[620px] max-w-[calc(100vw-64px)] flex-col rounded-dialog border border-line bg-panel"
    >
      <div className="flex flex-none items-baseline gap-3 border-b border-line-subtle px-[22px] pt-5 pb-3.5">
        <span className="text-[17px] font-semibold">Preferences</span>
        <span className="font-mono text-small text-fg-muted">{keyLabel('prefs.open')}</span>
        <div className="flex-1" />
        <button
          id={IDS.dialogPrimary.prefs}
          type="button"
          onClick={close}
          className="px-1.5 py-px text-small text-fg-tertiary hover:text-fg"
        >
          Close {keyLabel('dialog.close')}
        </button>
      </div>
      <div className="min-h-0 overflow-auto px-[25px] pt-4 pb-5">
        <DetailControls rows={rows} labelWidth={150} />
        <div className="flex items-center gap-3 pt-4">
          <span className="w-[150px] flex-none text-[12.5px] text-fg-secondary">Keys</span>
          <Button size="sm" onClick={() => runCommand('keymap.open')}>
            Change keys…
          </Button>
          {changed > 0 && <span className="text-small text-fg-tertiary">{changed} changed from the preset</span>}
        </div>
      </div>
      <div className="flex-none border-t border-line-subtle px-[22px] py-2.5 font-mono text-[10.5px] text-fg-muted">
        {keys.move} move · {keys.adjust} change · {keys.coarse} coarse · {keys.reset} default ·{' '}
        {keyLabel('dialog.close')} close
      </div>
    </DialogShell>
  );
}
