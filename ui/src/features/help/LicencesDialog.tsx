import { commandTitle } from '../../commands';
import { useApp } from '../../store/app';
import { IDS } from '../../store/dom';
import { SheetDialog } from '../app/SheetDialog';

/** Halid's licence, and the bundled notices of every crate and package it ships (FR-HELP-03). */
export function LicencesDialog() {
  const notices = useApp((s) => s.notices);
  return (
    <SheetDialog
      overlay="licences"
      title={commandTitle('help.licences')}
      aside={<span className="text-small text-fg-tertiary">Halid: MIT or Apache 2.0, at your choice</span>}
      component="LicencesDialog"
      screenLabel="Licences"
      className="h-full max-h-190 w-180"
    >
      {/* Focused, so ↑ ↓ and the page keys scroll it. */}
      <div
        id={IDS.dialogPrimary.licences}
        tabIndex={0}
        role="region"
        aria-label="Licences"
        className="min-h-0 flex-1 overflow-auto px-5.5 py-4 outline-none"
      >
        {notices === undefined ? (
          <p className="text-control text-fg-tertiary">Reading the notices…</p>
        ) : notices === null ? (
          <p className="text-control leading-normal text-fg-secondary">
            This build carries no third-party notices: the release builds do, in THIRD-PARTY-NOTICES.md beside the app.
          </p>
        ) : (
          <pre
            data-part="notices"
            className="font-mono text-caption leading-normal whitespace-pre-wrap text-fg-secondary"
          >
            {notices}
          </pre>
        )}
      </div>
    </SheetDialog>
  );
}
