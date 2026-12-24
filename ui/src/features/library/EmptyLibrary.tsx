import { runCommand } from '../../commands';
import { Button, EmptyStrip } from '../../ui';

export function EmptyLibrary() {
  return (
    <div
      data-screen-label="Empty library"
      className="flex min-h-0 flex-1 flex-col items-center justify-center-safe gap-5.5 overflow-auto p-10"
    >
      <EmptyStrip className="w-105 max-w-[80vw]" />
      <div className="flex flex-col items-center gap-2 text-center">
        <div className="text-sheet-title font-medium">No rolls yet</div>
        <div className="max-w-105 leading-normal text-pretty text-fg-secondary">
          Import a folder of RAW files — one roll photographed frame by frame. Files stay where they are; the library
          only keeps track of them.
        </div>
      </div>
      <div className="flex items-center gap-2.5">
        <Button variant="primary" size="32" className="text-body" onClick={() => runCommand('import.open')}>
          Import a roll…
        </Button>
        <span className="text-small text-fg-tertiary">or drop a folder anywhere</span>
      </div>
      <div className="flex items-center gap-1 text-small text-fg-tertiary">
        Scans with Halid settings already, from another computer?
        <Button variant="ghost" size="26" onClick={() => runCommand('import.findScans')}>
          Find scans in a folder…
        </Button>
      </div>
      <div className="flex items-center gap-1 text-small text-fg-tertiary">
        New to Halid?
        <Button variant="ghost" size="26" onClick={() => runCommand('welcome.open')}>
          Welcome
        </Button>
        ·
        <Button variant="ghost" size="26" onClick={() => runCommand('guide.open')}>
          Flat-field guide
        </Button>
      </div>
    </div>
  );
}
