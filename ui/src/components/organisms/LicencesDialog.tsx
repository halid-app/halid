import { useApp } from '../../store/app';
import { IDS } from '../../store/dom';
import { SheetDialog } from '../templates/SheetDialog';

/**
 * The licences (FR-HELP-03): Halid's own, and the third-party notices the
 * app is bundled with, every crate and package it ships, with their texts.
 */
export function LicencesDialog() {
  const notices = useApp((s) => s.notices);
  return (
    <SheetDialog
      overlay="licences"
      title="Licences"
      aside={<span className="text-small text-fg-tertiary">Halid: MIT or Apache 2.0, at your choice</span>}
      component="LicencesDialog"
      screenLabel="Licences"
      className="h-[calc(100vh-64px)] max-h-[760px] w-[720px]"
    >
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
    </SheetDialog>
  );
}
