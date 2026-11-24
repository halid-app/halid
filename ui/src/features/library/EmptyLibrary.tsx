import { runCommand } from '../../commands';
import { useApp } from '../../store/app';
import { Button, SprocketBand } from '../../ui';

/** "No rolls yet": a hint strip with dashed frames, the import action, and the welcome and the guide. */
export function EmptyLibrary() {
  const goImport = useApp.getState().goImport;
  const perf = (
    <SprocketBand pitch={17.5} height={14} holeHeight={7} colour="var(--color-perforation-empty)" offset={0} />
  );
  return (
    <div
      data-screen-label="Empty library"
      className="flex min-h-0 flex-1 flex-col items-center justify-center-safe gap-5.5 overflow-auto p-10"
    >
      <div className="w-105 max-w-[80vw] bg-film-base px-2.5">
        {perf}
        <div className="flex gap-2.5">
          {[0, 1, 2].map((i) => (
            <div key={i} className="aspect-[1.5] flex-1 border border-dashed border-selected" />
          ))}
        </div>
        {perf}
        <div className="flex h-4.5 items-center font-mono text-badge font-medium tracking-[.12em] text-edge">
          ▸ 00 00A ▸ 01 01A
        </div>
      </div>
      <div className="flex flex-col items-center gap-2 text-center">
        <div
          // eslint-disable-next-line no-restricted-syntax -- the empty library's heading, the one text at its size
          className="text-[18px] font-medium"
        >
          No rolls yet
        </div>
        <div className="max-w-105 leading-normal text-pretty text-fg-secondary">
          Import a folder of RAW files — one roll photographed frame by frame. Files stay where they are; the library
          only keeps track of them.
        </div>
      </div>
      <div className="flex items-center gap-2.5">
        <Button
          variant="primary"
          size="32"
          // eslint-disable-next-line no-restricted-syntax -- a browser's own button text, as the design has it here
          className="text-[13.33px]"
          onClick={() => goImport()}
        >
          Import a roll…
        </Button>
        <span className="text-small text-fg-muted">or drop a folder anywhere</span>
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
