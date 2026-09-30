import { useApp } from '../../store/app';
import { IDS } from '../../store/dom';
import { KeyCap } from '../atoms';
import { DialogShell } from './Dialog';

type Row = [keys: string[], label: string];

const GROUPS: { t: string; rows: Row[] }[] = [
  {
    t: 'CORRECTIONS · EDIT',
    rows: [
      [['Q', 'A'], 'Density + / −  (darker / lighter)'],
      [['W', 'S'], 'Cyan + / −'],
      [['E', 'D'], 'Magenta + / −'],
      [['R', 'F'], 'Yellow + / −'],
      [['T', 'G'], 'Contrast + / −'],
      [['⇧'], 'Hold with any of the above: ×4 steps'],
      [['⌫'], 'Reset frame to auto'],
      [['='], "Copy previous frame's steps"],
    ],
  },
  {
    t: 'ACCEPT & MOVE',
    rows: [
      [['↵'], 'Accept and go to next frame'],
      [['Space'], 'Toggle accepted · unskips a skipped frame'],
      [['⇧', '↵'], 'Accept strip, go to next strip'],
      [['Ctrl', '⇧', '↵'], 'Apply steps to remaining frames'],
      [['X'], 'Skip / unskip frame'],
      [['←', '→'], 'Previous / next frame'],
      [['↑', '↓'], 'Previous / next strip  ·  roll in library'],
      [['Home', 'End'], 'First / last frame'],
    ],
  },
  {
    t: 'VIEW',
    rows: [
      [['V'], 'Review layout: overview → strip → single  ·  strips ↔ sleeves (library)'],
      [['Z'], 'Review ↔ edit frame'],
      [['\\'], 'Hold: show before image'],
      [['?'], 'This sheet'],
      [['Esc'], 'Close overlay, otherwise previous page'],
    ],
  },
  {
    t: 'GO',
    rows: [
      [['Ctrl', '['], 'Back one level'],
      [['Ctrl', 'L'], 'Library'],
      [['Ctrl', 'E'], 'Export'],
      [['Ctrl', 'I'], 'Import'],
      [['Ctrl', 'Z'], 'Undo'],
      [['Ctrl', 'F'], 'Search library'],
      [['P'], 'Set as pick (roll page)'],
    ],
  },
  {
    t: 'SLEEVE PAGE',
    rows: [
      [['↵'], 'Open scanning'],
      [['E'], 'Edit roll page'],
      [['←', '→'], 'Previous / next page'],
      [['Esc'], 'Close'],
    ],
  },
  {
    t: 'EVERYWHERE',
    rows: [
      [[':'], 'Command palette (also Ctrl K)'],
      [['Ctrl', 'J'], 'Next item in palette (also Ctrl N, ↓)'],
      [['Ctrl', 'K'], 'Previous item (in palette; also Ctrl P, ↑)'],
      [['Tab'], 'Focus next control · Esc returns'],
      [['B'], 'Cycle surround (scanning, detail)'],
      [['1', '…', '9'], 'Edit tabs Lab … Export'],
    ],
  },
  {
    t: 'LIBRARY · ROLL · IMPORT · REVIEW',
    rows: [
      [['j', 'k'], 'Down / up (same as ↓ ↑)'],
      [['h', 'l'], 'Left / right (same as ← →)'],
      [['g', 'g'], 'First roll'],
      [['G'], 'Last roll'],
      [['/'], 'Search'],
      [['o'], 'Open scanning'],
      [['Space'], 'Sleeve page (library)'],
      [['i'], 'Edit roll fields (roll page)'],
      [['⌫'], 'Previous step (import)'],
    ],
  },
];

/** The keyboard sheet (`?`). */
export function ShortcutSheet() {
  const open = useApp((s) => s.overlay === 'keys');
  const setOverlay = useApp.getState().setOverlay;
  return (
    <DialogShell
      open={open}
      onClose={() => setOverlay(null)}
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
          <button type="button" onClick={() => setOverlay(null)} className="px-1.5 py-px text-small text-fg-tertiary">
            Close Esc
          </button>
        </div>
        <div className="grid grid-cols-[repeat(auto-fit,minmax(300px,1fr))] gap-x-9 gap-y-6">
          {GROUPS.map((g) => (
            <div key={g.t} className="flex flex-col gap-2">
              <div className="border-b border-line-sheet pb-1 font-mono text-label font-semibold tracking-[.16em] text-fg-muted">
                {g.t}
              </div>
              {g.rows.map(([keys, label]) => (
                <div
                  key={label}
                  className="grid grid-cols-[112px_minmax(0,1fr)] items-center gap-3 text-[12.5px] text-fg-soft"
                >
                  <span className="flex flex-wrap gap-1">
                    {keys.map((k, i) => (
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
