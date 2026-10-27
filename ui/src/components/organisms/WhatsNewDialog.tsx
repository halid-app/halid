import { useMemo } from 'react';
import { runCommand } from '../../commands';
import { parseChangelog, since } from '../../domain/changelog';
import { showDay } from '../../domain/dates';
import { useAppInfo } from '../../hooks/useAppInfo';
import { keyLabel } from '../../keys/describe';
import { useApp } from '../../store/app';
import { IDS } from '../../store/dom';
import { ChangelogText } from '../molecules';
import { DialogShell } from './Dialog';

/**
 * What's new (NFR-DIST-02): the changelog the app is bundled with. From Help,
 * every release; once after an update, the releases since the version that
 * ran before.
 */
export function WhatsNewDialog() {
  const open = useApp((s) => s.overlay === 'whatsNew');
  const changelog = useApp((s) => s.changelog);
  const from = useApp((s) => s.whatsNewSince);
  const info = useAppInfo(open);
  const all = useMemo(() => (changelog ? parseChangelog(changelog) : []), [changelog]);
  const newer = from ? since(all, from) : [];
  // After an update the releases since; from Help, or with nothing newer, all of them.
  const shown = newer.length ? newer : all;
  // One release after an update is the title's: its date goes beside it.
  const one = newer.length === 1 ? newer[0] : null;
  const close = () => runCommand('dialog.close');
  return (
    <DialogShell
      open={open}
      onClose={close}
      title="What’s new"
      focusId={IDS.dialogPrimary.whatsNew}
      component="WhatsNewDialog"
      screenLabel="What’s new"
      className="flex max-h-[min(760px,calc(100vh-64px))] w-[640px] max-w-[calc(100vw-64px)] flex-col rounded-dialog border border-line bg-panel"
    >
      <div className="flex flex-none items-baseline gap-3 border-b border-line-subtle px-[22px] pt-5 pb-3.5">
        <span className="text-[17px] font-semibold">
          {newer.length && info ? `What’s new in Halid ${info.version}` : 'What’s new'}
        </span>
        {one?.date && <span className="text-small text-fg-tertiary">{showDay(one.date)}</span>}
        {newer.length > 1 && <span className="text-small text-fg-tertiary">Since {from}</span>}
        <div className="flex-1" />
        <button type="button" onClick={close} className="px-1.5 py-px text-small text-fg-tertiary hover:text-fg">
          Close {keyLabel('dialog.close')}
        </button>
      </div>
      {/* Focused, so ↑ ↓ and the page keys scroll it. */}
      <div
        id={IDS.dialogPrimary.whatsNew}
        tabIndex={-1}
        className="min-h-0 overflow-auto px-[22px] pt-4 pb-6 outline-none"
      >
        {changelog === undefined ? (
          <p className="text-[12.5px] text-fg-tertiary">Reading the changelog…</p>
        ) : shown.length ? (
          <ChangelogText versions={shown} current={newer.length ? undefined : info?.version} headings={!one} />
        ) : (
          <p className="text-[12.5px] leading-normal text-fg-secondary">
            This build carries no changelog: the release builds do, and each release on GitHub has its notes.
          </p>
        )}
      </div>
    </DialogShell>
  );
}
