import { runCommand } from '../../commands';
import { keyLabel } from '../../keys/describe';
import { useApp } from '../../store/app';
import { IDS } from '../../store/dom';
import { DialogShell } from './Dialog';

/**
 * The licences (FR-HELP-03): Halid's own, and the third-party notices the
 * app is bundled with, every crate and package it ships, with their texts.
 */
export function LicencesDialog() {
  const open = useApp((s) => s.overlay === 'licences');
  const notices = useApp((s) => s.notices);
  const close = () => runCommand('dialog.close');
  return (
    <DialogShell
      open={open}
      onClose={close}
      title="Licences"
      focusId={IDS.dialogPrimary.licences}
      component="LicencesDialog"
      screenLabel="Licences"
      className="flex h-[calc(100vh-64px)] max-h-[760px] w-[720px] max-w-[calc(100vw-64px)] flex-col rounded-dialog border border-line bg-panel"
    >
      <div className="flex flex-none items-baseline gap-3 border-b border-line-subtle px-[22px] pt-5 pb-3.5">
        <span className="text-[17px] font-semibold">Licences</span>
        <span className="text-small text-fg-tertiary">Halid: MIT or Apache 2.0, at your choice</span>
        <div className="flex-1" />
        <button type="button" onClick={close} className="px-1.5 py-px text-small text-fg-tertiary hover:text-fg">
          Close {keyLabel('dialog.close')}
        </button>
      </div>
      {/* Focused, so ↑ ↓ and the page keys scroll it. */}
      <div
        id={IDS.dialogPrimary.licences}
        tabIndex={-1}
        className="min-h-0 flex-1 overflow-auto px-[22px] py-4 outline-none"
      >
        {notices === undefined ? (
          <p className="text-[12.5px] text-fg-tertiary">Reading the notices…</p>
        ) : notices === null ? (
          <p className="text-[12.5px] leading-normal text-fg-secondary">
            This build carries no third-party notices: the release builds do, in THIRD-PARTY-NOTICES.md beside the app.
          </p>
        ) : (
          <pre
            data-part="notices"
            className="font-mono text-[11px] leading-normal whitespace-pre-wrap text-fg-secondary"
          >
            {notices}
          </pre>
        )}
      </div>
    </DialogShell>
  );
}
