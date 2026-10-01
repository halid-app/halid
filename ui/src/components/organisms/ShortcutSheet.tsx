import { runCommand } from '../../commands';
import { keyLabel } from '../../keys/describe';
import { shortcutSheet } from '../../keys/sheet';
import { useApp } from '../../store/app';
import { IDS } from '../../store/dom';
import { KeyCap } from '../atoms';
import { DialogShell } from './Dialog';

/** The keyboard sheet (`?`). */
export function ShortcutSheet() {
  const open = useApp((s) => s.overlay === 'keys');
  const close = () => runCommand('dialog.close');
  return (
    <DialogShell
      open={open}
      onClose={close}
      title="Keyboard"
      focusId={IDS.dialogPrimary.keys}
      component="ShortcutSheet"
      screenLabel="Shortcut sheet"
      className="max-h-[calc(100vh-64px)] w-[1040px] max-w-[calc(100vw-64px)]"
    >
      <div
        id={IDS.dialogPrimary.keys}
        tabIndex={-1}
        className="max-h-[calc(100vh-64px)] overflow-auto rounded-dialog border border-line bg-panel px-[30px] pt-[26px] pb-[30px] outline-none"
      >
        <div className="flex items-baseline gap-3.5 pb-5">
          <span className="text-[17px] font-semibold">Keyboard</span>
          <span className="text-[12.5px] text-fg-tertiary">
            Keys match by position — the same keys work on AZERTY, QWERTZ and other layouts.
          </span>
          <div className="flex-1" />
          <button type="button" onClick={close} className="px-1.5 py-px text-small text-fg-tertiary">
            Close {keyLabel('dialog.close')}
          </button>
        </div>
        <div className="grid grid-cols-[repeat(auto-fit,minmax(300px,1fr))] gap-x-9 gap-y-6">
          {shortcutSheet().map((g) => (
            <div key={g.title} className="flex flex-col gap-2">
              <div className="border-b border-line-sheet pb-1 font-mono text-label font-semibold tracking-[.16em] text-fg-muted">
                {g.title}
              </div>
              {g.rows.map(({ caps, label }) => (
                <div
                  key={label}
                  className="grid grid-cols-[112px_minmax(0,1fr)] items-center gap-3 text-[12.5px] text-fg-soft"
                >
                  <span className="flex flex-wrap gap-1">
                    {caps.map((k, i) => (
                      <KeyCap key={i} size="md">
                        {k}
                      </KeyCap>
                    ))}
                  </span>
                  <span className="whitespace-pre-wrap">{label}</span>
                </div>
              ))}
            </div>
          ))}
        </div>
      </div>
    </DialogShell>
  );
}
