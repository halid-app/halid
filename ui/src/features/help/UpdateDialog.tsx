import { parseChangelog, since } from '../../domain/changelog';
import { isActive } from '../../domain/exportJobs';
import { useApp } from '../../store/app';
import { useData } from '../../store/data';
import { useAppInfo } from '../../hooks/useAppInfo';
import { ChangelogMarkdown, ChangelogText } from './ChangelogText';
import { cancel, ConfirmDialog } from '../app/ConfirmDialog';

/**
 * A newer release's notes: the releases after the running one, when they're a
 * changelog's (the manifest carries the latest few, NFR-DIST-02); else as written.
 */
function UpdateNotes({ notes, version, running }: { notes: string; version: string; running: string | undefined }) {
  const versions = parseChangelog(notes);
  const newer = running ? since(versions, running, version) : [];
  const own = versions.filter((v) => v.version === version);
  const shown = newer.length ? newer : own.length ? own : versions;
  return shown.length ? (
    // One release is the title's: no heading of its own.
    <ChangelogText versions={shown} headings={shown.length > 1 || shown[0].version !== version} />
  ) : (
    <ChangelogMarkdown>{notes}</ChangelogMarkdown>
  );
}

/** A newer release (NFR-DIST-02): its version and notes, installed only when asked, never during an export. */
export function UpdateDialog() {
  const open = useApp((s) => s.overlay === 'update');
  const update = useApp((s) => s.update);
  const exporting = useData((d) => d.exports.some(isActive));
  const running = useAppInfo(open)?.version;
  return (
    <ConfirmDialog
      overlay="update"
      when={!!update}
      title={update ? `Halid ${update.version} is out` : 'An update'}
      heading={<>Halid {update?.version} is out</>}
      width="w-[520px]"
      component="UpdateDialog"
      screenLabel="An update"
      actions={[
        cancel('Later'),
        { label: 'Install and restart', command: 'update.install', primary: true, disabled: exporting },
      ]}
    >
      {update?.notes && (
        <div data-part="notes" className="max-h-[320px] overflow-auto">
          <UpdateNotes notes={update.notes} version={update.version} running={running} />
        </div>
      )}
      <span className="text-[12.5px] leading-[1.55] text-fg-tertiary">
        {exporting
          ? 'It can be installed once the export is written.'
          : 'Halid saves everything, installs it and starts again. Your rolls and settings stay as they are.'}
      </span>
    </ConfirmDialog>
  );
}
