import { runCommand } from '../../commands';
import { isActive } from '../../domain/exportJobs';
import { useApp } from '../../store/app';
import { useData } from '../../store/data';
import { Button, Toast } from '../../ui';

/** What installing does, or why it waits. */
export const installNote = (exporting: boolean) =>
  exporting
    ? 'It can be installed once the export is written.'
    : 'Halid saves everything, installs it and starts again. Your rolls and settings stay as they are.';

/** A release downloaded while Halid was open (NFR-DIST-02): it stays until answered. */
export function UpdateToast() {
  const update = useApp((s) => (s.updateReady ? s.update : null));
  const exporting = useData((d) => d.exports.some(isActive));
  if (!update) return null;
  return (
    <Toast component="UpdateToast" title={`Halid ${update.version} is ready`} lines={[installNote(exporting)]}>
      <Button variant="text" size="24" className="px-2" onClick={() => useApp.setState({ updateReady: false })}>
        Later
      </Button>
      <Button size="24" onClick={() => useApp.getState().showUpdate()}>
        What’s new
      </Button>
      <Button size="24" disabled={exporting} onClick={() => runCommand('update.install')}>
        Install and restart
      </Button>
    </Toast>
  );
}
