import type { ReactNode } from 'react';
import { runCommand } from '../../commands';
import { keyLabel } from '../../keys/describe';
import { useApp } from '../../store/app';
import { IDS } from '../../store/dom';
import { DialogShell } from './Dialog';

const LINE = 'var(--color-fg-soft)';
const QUIET = 'var(--color-line-emphasis)';
const LABEL = { fill: 'var(--color-fg-tertiary)', fontSize: 10, fontFamily: 'var(--font-mono)' } as const;

/** The rig from the side: the same camera, lens and distance as the roll, and only the light in the holder. */
function RigFigure() {
  return (
    <svg
      viewBox="0 0 440 112"
      className="w-full"
      role="img"
      aria-label="Camera, lens, an empty holder and the light, in a row"
    >
      <rect x="8" y="24" width="64" height="44" rx="3" fill="var(--color-raised)" stroke={LINE} />
      <rect x="72" y="32" width="44" height="28" rx="2" fill="var(--color-raised)" stroke={LINE} />
      <line x1="116" y1="46" x2="248" y2="46" stroke={QUIET} strokeDasharray="3 4" />
      <rect x="248" y="14" width="10" height="64" fill="var(--color-raised)" stroke={LINE} />
      <rect x="300" y="10" width="20" height="72" rx="2" fill="var(--color-fg-soft)" />
      {[0, 1, 2].map((i) => (
        <line key={i} x1="296" y1={24 + i * 22} x2="266" y2={24 + i * 22} stroke={QUIET} />
      ))}
      <text x="8" y="92" {...LABEL}>
        same camera
      </text>
      <text x="72" y="104" {...LABEL}>
        same lens, aperture, focus
      </text>
      <text x="214" y="92" {...LABEL}>
        empty, or clear leader
      </text>
      <text x="338" y="50" {...LABEL}>
        the light
      </text>
    </svg>
  );
}

/** Three channels' histograms, the brightest just short of clipping. */
function ExposureFigure() {
  const hump = (x: number, w: number, h: number) =>
    `M ${x - w} 84 C ${x - w / 2} 84, ${x - w / 3} ${84 - h}, ${x} ${84 - h} S ${x + w / 2} 84, ${x + w} 84`;
  return (
    <svg
      viewBox="0 0 440 112"
      className="w-full"
      role="img"
      aria-label="A histogram whose brightest channel ends just before clipping"
    >
      <line x1="8" y1="84" x2="400" y2="84" stroke={QUIET} />
      <path d={hump(250, 70, 40)} fill="none" stroke={QUIET} />
      <path d={hump(290, 70, 52)} fill="none" stroke="var(--color-fg-tertiary)" />
      <path d={hump(330, 62, 64)} fill="none" stroke={LINE} strokeWidth="1.5" />
      <line x1="396" y1="10" x2="396" y2="88" stroke={LINE} strokeDasharray="3 3" />
      <text x="352" y="104" {...LABEL}>
        clipping
      </text>
      <text x="236" y="14" {...LABEL}>
        brightest channel: just below
      </text>
      <text x="8" y="104" {...LABEL}>
        darker
      </text>
    </svg>
  );
}

function Section({ title, figure, children }: { title: string; figure?: ReactNode; children: ReactNode }) {
  return (
    <section className="flex flex-col gap-2.5 pt-5">
      <h3 className="font-mono text-label font-semibold tracking-[.16em] text-fg-muted">{title}</h3>
      {figure && <div className="rounded-control border border-line-subtle bg-app px-3 py-2.5">{figure}</div>}
      <ul className="flex list-disc flex-col gap-1.5 pl-5 text-[12.5px] leading-normal text-pretty text-fg-secondary">
        {children}
      </ul>
    </section>
  );
}

/**
 * The flat-field guide (FR-HELP-02, SPEC §4): opened from Help, from the
 * import's no-flat notice and from the NO FLAT-FIELD badge. Esc goes back
 * to where it was opened.
 */
export function FlatFieldGuide() {
  const open = useApp((s) => s.overlay === 'guide');
  const close = () => runCommand('dialog.close');
  return (
    <DialogShell
      open={open}
      onClose={close}
      title="Flat-field guide"
      focusId={IDS.dialogPrimary.guide}
      component="FlatFieldGuide"
      screenLabel="Flat-field guide"
      className="flex max-h-[calc(100vh-64px)] w-[640px] max-w-[calc(100vw-64px)] flex-col rounded-dialog border border-line bg-panel"
    >
      <div className="flex flex-none items-baseline gap-3 border-b border-line-subtle px-[22px] pt-5 pb-3.5">
        <span className="text-[17px] font-semibold">Shooting a flat-field</span>
        <div className="flex-1" />
        <button type="button" onClick={close} className="px-1.5 py-px text-small text-fg-tertiary hover:text-fg">
          Close {keyLabel('dialog.close')}
        </button>
      </div>
      {/* Focused, so ↑ ↓ and the page keys scroll it. */}
      <div
        id={IDS.dialogPrimary.guide}
        tabIndex={-1}
        className="min-h-0 overflow-auto px-[22px] pt-1 pb-6 outline-none"
      >
        <p className="pt-3 text-[13px] leading-normal text-pretty text-fg">
          A flat-field is one frame of nothing but your light, through your lens. Halid divides every frame by it, which
          takes out the falloff the lens and the light add towards the corners, so the edges match the middle. It’s
          optional, but strongly recommended. Shoot one for each scanning setup, and use it on every roll.
        </p>
        <Section title="SET UP AS FOR THE ROLL" figure={<RigFigure />}>
          <li>
            Use the same lens, aperture, focus distance and magnification as the roll. Don’t refocus or zoom between the
            flat and the roll.
          </li>
          <li>
            Leave the holder empty, just the light, or put clear, unexposed leader in it. Clear leader also gives the
            film base.
          </li>
          <li>Shoot RAW with the same camera and settings. A slightly blurred flat is fine: Halid blurs it anyway.</li>
        </Section>
        <Section title="EXPOSE TO JUST BELOW CLIPPING" figure={<ExposureFigure />}>
          <li>Expose so the brightest channel sits just below clipping. Halid checks it when you add the flat.</li>
          <li>
            Expose the roll the same way: the brightest channel of the film’s unexposed rebate just below clipping. An
            underexposed scan loses the dense highlights.
          </li>
        </Section>
        <Section title="WHEN TO TAKE A NEW ONE">
          <li>Whenever you change the lens, the aperture, the magnification or the light source.</li>
          <li>
            A scan keeps the flat it was made with, so a new flat changes nothing already imported. Change setup… on the
            roll page moves a scan to another.
          </li>
        </Section>
        <p className="pt-5 text-small leading-normal text-fg-tertiary">
          Add the flat when you import a roll, at its scan setup, or later from the roll page.
        </p>
      </div>
    </DialogShell>
  );
}
