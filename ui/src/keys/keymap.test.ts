// Pins the hint lines and the shortcut sheet to the v6 handoff's copy, and checks the key map for clashes.
import { describe, expect, it } from 'vitest';
import { formatKeys, parseKeys, sameChord } from './chord';
import { keyLabel } from './describe';
import { resolve } from './dispatcher';
import { resolveHints } from './hints';
import { actionOf, KEYMAPS, LETTERS } from './keymap';
import { clashes, rebindable } from './remap';
import { writeKeysAsMac } from './platform';
import { SCREEN_SCOPES } from './scopes';
import { shortcutSheet } from './sheet';
import { scanHints } from '../features/scan/scanHints';
import { REVEAL } from '../domain/exportJobs';
import { preferences, useData } from '../store/data';
import type { Preferences } from '../backend/contract.gen';

/** As if the backend had sent these preferences. */
const prefer = (change: (p: Preferences) => Preferences) => useData.setState({ preferences: change(preferences()) });

const keysOf = (hints: { k: string }[]) => hints.map((h) => h.k);

/** On purpose: Esc leaves what's inside first, Tab moves within Edit, Ctrl I scans the roll on show. */
const TAKEN_FROM_EVERYWHERE = ['Esc', 'Tab', '⇧ Tab', 'Ctrl I'];

describe.each(Object.entries(KEYMAPS))('the %s key map', (_, keymap) => {
  it('binds each key at most once per scope', () => {
    const seen = new Map<string, string>();
    for (const b of keymap) {
      const id = `${b.scope} ${formatKeys(b.keys)} ${JSON.stringify(b.keys)}`;
      expect(seen.get(id), `${formatKeys(b.keys)} in ${b.scope}`).toBeUndefined();
      seen.set(id, b.command);
    }
  });

  it('never binds a key that also starts a sequence in the same scope', () => {
    for (const seq of keymap.filter((b) => b.keys.length > 1))
      for (const b of keymap.filter((x) => x.scope === seq.scope && x.keys.length < seq.keys.length))
        expect(
          b.keys.every((c, i) => sameChord(c, seq.keys[i])),
          `${formatKeys(b.keys)} vs ${formatKeys(seq.keys)} in ${seq.scope}`,
        ).toBe(false);
  });

  it('clashes only where an inner place takes one of everywhere’s keys on purpose', () => {
    for (const b of keymap)
      for (const c of clashes(keymap, actionOf(b), b.keys)) {
        const what = `${b.scope} ${b.command} | ${c.scope} ${c.command}`;
        expect([b.scope, c.scope], what).toContain('global');
        expect(TAKEN_FROM_EVERYWHERE, what).toContain(formatKeys(b.keys));
      }
  });

  it('binds few commands in more than one scope: a key the user changed follows the rest to another (#679)', () => {
    const scopes = new Map<string, Set<string>>();
    for (const { action: a } of rebindable(keymap))
      scopes.set(a.command, (scopes.get(a.command) ?? new Set()).add(a.scope));
    // Moving one of these to another scope loses a key the user gave it, as nothing says which it was.
    expect(Object.fromEntries([...scopes].filter(([, s]) => s.size > 1).map(([c, s]) => [c, [...s]]))).toEqual({
      'frame.previous': ['scan', 'review'],
      'frame.next': ['scan', 'review'],
      'named.up': ['dialog.recipes', 'dialog.presets'],
      'named.down': ['dialog.recipes', 'dialog.presets'],
      'named.delete': ['dialog.recipes', 'dialog.presets'],
      'named.enter': ['dialog.recipes', 'dialog.presets'],
    });
  });

  it('gives the date picker the keys its footer names (arrows day · PgUp/Dn month · ↵)', () => {
    const date = keymap.filter((b) => b.scope === 'dateField');
    const moves = (arg: string) => date.filter((b) => b.command === 'date.move' && arg in (b.args as object));
    expect(moves('days').map((b) => formatKeys(b.keys))).toEqual(['←', '→', '↑', '↓']);
    expect(moves('months').map((b) => formatKeys(b.keys))).toEqual(['PgUp', 'PgDn']);
    expect(formatKeys(date.find((b) => b.command === 'date.pick')!.keys)).toBe('↵');
  });
});

describe('Help’s key (FR-HELP-03)', () => {
  const opens = (keys: string) => {
    const found = resolve([...parseKeys(keys)], ['global']);
    return found?.kind === 'bound' && found.binding.command;
  };

  it('is ⌘? on macOS, where F1 needs Fn, and F1 elsewhere; either opens Help', () => {
    expect(keyLabel('help.open')).toBe('F1');
    writeKeysAsMac(true);
    try {
      expect(keyLabel('help.open')).toBe('⌘?');
      expect([opens('Ctrl+?'), opens('F1')]).toEqual(['help.open', 'help.open']);
    } finally {
      writeKeysAsMac(false);
    }
    expect([opens('Ctrl+?'), opens('F1')]).toEqual(['help.open', 'help.open']);
  });
});

describe('hint lines match the handoff', () => {
  it('Review: the decisions first, accept and skip drawn brighter', () => {
    expect(keysOf(scanHints(false, 'grid'))).toEqual([
      '← → h l',
      '↑ ↓ j k',
      '↵',
      'X',
      'Z',
      'N',
      '⇧↵',
      'Space',
      'V',
      'B',
      '⇧← ⇧→',
      '\\',
      '?',
    ]);
    expect(
      scanHints(false, 'grid')
        .filter((h) => h.strong)
        .map((h) => h.t),
    ).toEqual(['accept', 'skip']);
  });

  it('Edit: frame and undo before accept, which the frame panel shows', () => {
    expect(keysOf(scanHints(true, 'grid'))).toEqual([
      'WER SDF',
      'UIO JKL',
      '⇧',
      '← →',
      'Ctrl Z',
      '↵',
      'Space',
      '\\',
      'Ctrl B',
      'V',
      'Tab',
      'C',
      '⇧C',
      '[ ]',
      'H',
      'P',
      'Ctrl = −',
      '1–5',
      'Z',
      '?',
    ]);
  });

  it('Edit on B&W: only the steps it has, D and K', () => {
    const hints = scanHints(true, 'grid', null, true, 1, 'bw');
    expect(hints.slice(0, 2).map((h) => `${h.k} ${h.t}`)).toEqual(['WE SD D K ±', '⇧ ×4']);
  });

  it('Edit leaves Tab out where it has no controls to go to: the Lab tab, the sidebar hidden', () => {
    expect(keysOf(scanHints(true, 'grid', null, false))).not.toContain('Tab');
  });

  it('Edit leaves V out in a window too short for the filmstrip', () => {
    expect(keysOf(scanHints(true, 'grid', null, true, 1, 'c41', true, false))).not.toContain('V');
  });

  it('Edit leaves the steps out while the sidebar, whose Lab tab prints them, is shown, and keeps Shift’s multiplier', () => {
    expect(keysOf(scanHints(true, 'grid', null, true, 1, 'c41', false)).slice(0, 3)).toEqual(['⇧', '← →', 'Ctrl Z']);
  });

  it('a sampler', () => {
    expect(keysOf(scanHints(true, 'grid', 'base'))).toEqual([
      'arrows',
      'Alt arrows',
      'Alt ⇧ arrows',
      '⇧',
      'N',
      'Ctrl = −',
      '↵',
      'Esc',
    ]);
    expect(scanHints(true, 'grid', 'neutral').map((h) => h.t)).toEqual([
      'move',
      'grow',
      'shrink',
      '×10',
      'apply',
      'cancel',
    ]);
  });

  it('clicking a hint runs its command', () => {
    const accept = scanHints(false, 'grid').find((h) => h.t === 'accept');
    const tabs = scanHints(true, 'grid').find((h) => h.t === 'tabs');
    const before = scanHints(true, 'grid').find((h) => h.t === 'hold: before');
    expect(accept?.onClick).toBeTypeOf('function');
    expect(tabs?.onClick).toBeUndefined();
    expect(before?.onClick).toBeUndefined();
  });

  it("scope decides: the library's letters, the sleeve's arrows", () => {
    const lib = resolveHints(
      [{ keys: ['library.down', 'library.up'], family: 'letter', label: '' }],
      SCREEN_SCOPES.library,
    );
    const sleeve = resolveHints([{ keys: ['sleeve.previous', 'sleeve.next'], label: '' }], ['sleeve']);
    expect(keysOf(lib)).toEqual(['j k']);
    expect(keysOf(sleeve)).toEqual(['← → h l']);
  });

  it("buttons print their command's primary key", () => {
    expect(
      ['import.open', 'export.open', 'nav.up', 'roll.deleteVariant', 'dialog.close'].map((c) => keyLabel(c as never)),
    ).toEqual(['Ctrl I', 'Ctrl E', 'Ctrl [', '⌫', 'Esc']);
  });
});

/** The sheet's rows, their caps one list as the handoff writes them (sheet.test.ts keeps each key's together). */
const sheetRows = () => shortcutSheet().map((g) => ({ t: g.title, rows: g.rows.map((r) => [r.caps.flat(), r.label]) }));

describe('shortcut sheet', () => {
  it('matches the handoff, row for row', () => {
    expect(sheetRows()).toEqual([...V6_SHEET, SELECTION_GROUP, KEYS_GROUP, HELP_GROUP]);
  });

  it('has a row for every key of the library, the roll page, Review, Edit and its modes', () => {
    const onSheet = new Set(shortcutSheet().flatMap((g) => g.rows.flatMap((r) => r.commands ?? [])));
    // Shown otherwise: Shift+Tab is Tab's way back.
    const elsewhere = new Set(['focus.previous', 'edit.focusControls']);
    const main = ['global', 'library', 'roll', 'libraryPages', 'sleeve', 'selection', 'scan', 'review', 'edit', 'mode'];
    const missing = LETTERS.filter(
      (b) => b.hint && main.includes(b.scope) && !onSheet.has(b.command) && !elsewhere.has(b.command),
    ).map((b) => `${b.scope}: ${b.command}`);
    expect(new Set(missing)).toEqual(new Set());
  });

  it('with the Numpad preset, has §7.3’s keys and every other key as in Letters', () => {
    prefer((p) => ({ ...p, keys: 'numpad' }));
    const [corrections, accept, ...rest] = sheetRows();
    expect(corrections.rows).toEqual([
      [['Num 7', 'Num 4'], 'Density + / −  (darker / lighter)'],
      [['Num *', 'Num /'], 'Contrast + / −'],
      [['Num .', 'Num 0'], 'Saturation + / −'],
      [['Num 8', 'Num 5'], 'Cyan + / −'],
      [['Num 9', 'Num 6'], 'Magenta + / −'],
      [['Num +', 'Num −'], 'Yellow + / −'],
      [['⇧'], 'Hold with any of the above: ×4 steps'],
      [['⌫'], 'Reset frame to auto'],
      [['='], "Copy previous frame's steps"],
      [['G'], 'Pick neutral…'],
      [['⇧', 'B'], 'Sample the film base…'],
      [['A'], 'Lock the levels, or back to Auto'],
    ]);
    expect(accept.rows[0]).toEqual([['Num Enter', '↵'], 'Accept frame  ·  in Edit, then the next']);
    expect(accept.rows.slice(1)).toEqual(V6_SHEET[1].rows.slice(1));
    // Num Enter accepts a selection too.
    const NUMPAD_SELECTION = {
      ...SELECTION_GROUP,
      rows: SELECTION_GROUP.rows.map(([caps, t]) => [caps[0] === '↵' ? ['Num Enter', ...caps] : caps, t]),
    };
    expect(rest).toEqual([...V6_SHEET.slice(2), NUMPAD_SELECTION, KEYS_GROUP, HELP_GROUP]);
  });

  it('says what the step convention and multiplier make the keys do', () => {
    prefer((p) => ({ ...p, steps: { ...p.steps, invertDensity: true, coarseMultiplier: 5 } }));
    const [corrections] = sheetRows();
    expect(corrections.rows[0][1]).toBe('Density + / −  (lighter / darker)');
    expect(corrections.rows[6][1]).toBe('Hold with any of the above: ×5 steps');
  });
});

describe('Numpad hint lines', () => {
  it('Edit and Review show the keypad', () => {
    prefer((p) => ({ ...p, keys: 'numpad' }));
    expect(keysOf(scanHints(true, 'grid')).slice(0, 6)).toEqual([
      'Num pad',
      'Num pad',
      '⇧',
      '← →',
      'Ctrl Z',
      'Num Enter ↵',
    ]);
    expect(keysOf(scanHints(false, 'grid')).slice(2, 7)).toEqual(['Num Enter ↵', 'X', 'Z', 'N', '⇧↵']);
  });
});

/** v6's sheet, for the keys the app has so far. */
const V6_SHEET: { t: string; rows: [string[], string][] }[] = [
  {
    t: 'CORRECTIONS · EDIT',
    rows: [
      [['W', 'S'], 'Density + / −  (darker / lighter)'],
      [['E', 'D'], 'Contrast + / −'],
      [['R', 'F'], 'Saturation + / −'],
      [['U', 'J'], 'Cyan + / −'],
      [['I', 'K'], 'Magenta + / −'],
      [['O', 'L'], 'Yellow + / −'],
      [['⇧'], 'Hold with any of the above: ×4 steps'],
      [['⌫'], 'Reset frame to auto'],
      [['='], "Copy previous frame's steps"],
      [['G'], 'Pick neutral…'],
      [['⇧', 'B'], 'Sample the film base…'],
      [['A'], 'Lock the levels, or back to Auto'],
    ],
  },
  {
    t: 'ACCEPT & MOVE',
    rows: [
      // v6 moves on after either in both views; here only Edit does (FR-LAB-06).
      [['↵'], 'Accept frame  ·  in Edit, then the next'],
      [['Space'], 'Toggle accepted · unskips a skipped frame'],
      [['⇧', '↵'], 'Accept the frames on show, go to the next'],
      [['Ctrl', '⇧', '↵'], 'Apply steps to remaining frames'],
      [['X'], 'Skip / unskip frame  ·  in Edit, a skip goes to the next'],
      // Not in v6.
      [['N'], 'Next frame not accepted or skipped'],
      [['Alt', 'N'], 'Next frame marked CHECK CROP'],
      [['←', '→'], 'Previous / next frame'],
      [['↑', '↓'], 'Previous / next strip  ·  roll in library'],
      [['Home', 'End'], 'First / last frame'],
    ],
  },
  {
    t: 'VIEW',
    rows: [
      [['V'], 'Review layout: overview → strip → single  ·  strips ↔ sleeves (library)'],
      // Not in the handoff: the library's sort got a key in the style unification.
      [['S'], 'Library sort: shot date → scan date → stock → name'],
      [['Z'], 'Review ↔ edit frame'],
      [['\\'], 'Hold: show before image'],
      // Its command's title, its name everywhere, for the handoff's "This sheet".
      [['?'], 'Keyboard shortcuts'],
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
      // Redo (Ctrl ⇧Z, SPEC §7.4) is new since the handoff.
      [
        ['Ctrl', 'Z', 'Ctrl', '⇧', 'Z'],
        'Undo / redo  ·  in Review, an accept or skip  ·  in the library, a deleted variant',
      ],
      [['Ctrl', 'F'], 'Search library'],
      [['P'], 'Set as pick (roll page)'],
    ],
  },
  {
    t: 'SLEEVE PAGE',
    rows: [
      [['↵'], 'Open roll page'],
      [['o'], 'Open scanning'],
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
      [['B'], 'Cycle surround (review and edit, each remembered)'],
      [['Ctrl', 'D', 'Ctrl', 'U'], 'Scroll half a page down / up'],
      [['Ctrl', ','], 'Preferences'],
    ],
  },
  {
    t: 'LIBRARY · ROLL · IMPORT · REVIEW',
    rows: [
      [['j', 'k'], 'Down / up (same as ↓ ↑)'],
      [['h', 'l'], 'Left / right (same as ← →)'],
      [['g', 'g'], 'First roll'],
      [['G'], 'Last roll'],
      [['[', ']'], 'Previous / next month (library, by date)'],
      [['/'], 'Search'],
      [['↵'], 'Roll page (library)'],
      [['o'], 'Open scanning'],
      [['Space'], 'Sleeve page (library)'],
      [['f'], 'Filters (library)'],
      [['⇧', 'L'], 'Locate an offline roll’s folder (library)'],
      [['⇧', '⌫'], 'Remove the roll from the library (library)'],
      [['i'], 'Edit roll fields (roll page)'],
      [['⌫'], 'Previous step (import)'],
      [['F'], 'Choose another folder (import)'],
      [['←', '→'], 'Previous / next folder beside it (import)'],
    ],
  },
  {
    t: 'EDIT · CONTROLS',
    rows: [
      [['Tab', '⇧', 'Tab'], 'Next / previous control in the sidebar'],
      [['↑', '↓'], 'Adjust the focused control'],
      [['⇧', '↑', '↓'], 'Coarse steps'],
      [['↵'], 'Next option · type a value (sliders)'],
      [['0', '…', '9'], 'Type a value into a slider'],
      [['⇧', '↵'], 'Previous option'],
      [['⌫'], 'Reset the control to its default'],
      [['Esc'], 'Focus back to the image'],
      [['1', '…', '5'], 'Tabs: Lab Base Levels Frame Export'],
    ],
  },
  {
    t: 'EDIT · VIEW & GEOMETRY',
    rows: [
      [['C'], 'Crop mode'],
      [['⇧', 'C'], 'Edit the frame’s corners…'],
      [['Alt', 'C'], 'Detect the frame again'],
      [['[', ']'], 'Rotate 90° left / right'],
      [['H'], 'Flip horizontally'],
      [['⇧', 'H'], 'Flip the whole scan'],
      [['⇧', ']'], 'Turn the whole scan 180°'],
      [['P'], 'Clipping warnings'],
      [['Ctrl', '=', '−'], 'Zoom in / out'],
      [['Ctrl', '0'], 'Zoom to fit'],
      [['Ctrl', '1'], 'Zoom 100%'],
      [['Ctrl', 'B'], 'Hide / show the sidebar'],
      [['V'], 'Hide / show the filmstrip'],
      [['Alt', 'arrows'], 'Pan when zoomed (⇧ further)'],
    ],
  },
  {
    t: 'CROP MODE',
    rows: [
      [['arrows'], 'Move the box (⇧ ×10)'],
      [['Alt', 'arrows'], 'Push that edge out'],
      [['Alt', '⇧', 'arrows'], 'Pull that edge in'],
      [[',', '.'], 'Straighten −/+ 0.1° (⇧ 1°)'],
      [['⌫'], 'Reset to the detected frame'],
      // Undo in a mode (SPEC §10.2) is new since the handoff.
      [['Ctrl', 'Z', 'Ctrl', '⇧', 'Z'], 'Undo / redo in the mode'],
      [['↵'], 'Apply'],
      [['Esc'], 'Cancel'],
    ],
  },
  {
    t: 'CORNERS · SAMPLING',
    rows: [
      [['Tab', '⇧', 'Tab'], 'Next / previous corner or side'],
      [['arrows'], 'Move corner, side or patch (⇧ ×10)'],
      [['=', '−'], 'Side to the next edge out / in'],
      [['Alt', 'arrows'], 'Grow the patch (⇧ shrink)'],
      [['N'], 'Negative ↔ converted'],
      // v6 says "Zoom the capture (film base)": Pick neutral zooms the frame too.
      [['Ctrl', '=', '−'], 'Zoom in / out'],
      [['⌫'], 'Back to detected corners'],
      [['Ctrl', 'Z', 'Ctrl', '⇧', 'Z'], 'Undo / redo in the mode'],
      [['↵'], 'Apply · use as film base'],
      [['Esc'], 'Cancel'],
    ],
  },
  {
    t: 'SETTINGS',
    rows: [
      [['Ctrl', 'C'], 'Copy the frame’s settings'],
      [['Ctrl', 'V'], 'Paste (last selection)'],
      [['Ctrl', '⇧', 'V'], 'Paste, choose what'],
      [['Ctrl', '⌫'], 'Reset all but geometry'],
      [['Ctrl', '⇧', 'D'], 'Duplicate the variant'],
    ],
  },
  {
    t: 'ROLL PAGE',
    rows: [
      [['↵'], 'Open the variant'],
      [['C'], 'Into the variant’s conversion settings'],
      [['Ctrl', 'I'], 'New scan of this roll'],
      [['N'], 'New variant from auto'],
      [['Ctrl', '⇧', 'D'], 'Duplicate the variant'],
      [['R'], 'Rename the variant (also F2)'],
      [['U'], 'Change the scan’s setup'],
      [['⇧', '⌫'], 'Remove the scan from the library'],
      [['⌫'], 'Delete the variant'],
    ],
  },
  {
    t: 'EXPORT',
    rows: [
      [['Ctrl', 'E'], 'Export… (the variant open or selected · in the library, the roll’s pick)'],
      [['Ctrl', '⇧', 'E'], 'Export this frame… (review, edit)'],
      [['Ctrl', 'J'], 'Export queue, everywhere'],
      [['S'], 'Dialog: show / hide the settings'],
      [['F'], 'Dialog: whole roll ↔ this frame'],
      [['↵'], 'Dialog: export, as its main button says'],
      [['N'], 'Dialog: export every frame that isn’t skipped'],
      [['A'], 'Dialog: export all, skipped frames included'],
      [['{'], 'File name: list the tokens'],
      [['Ctrl', 'Q'], 'Quit (asks while exporting)'],
    ],
  },
  {
    t: 'EXPORT QUEUE',
    rows: [
      [['j', 'k'], 'Choose a job (also ↑ ↓)'],
      [['⌫'], 'Cancel the job (a running one: press twice) — written frames stay'],
      [['R'], 'Export the frames the job didn’t write'],
      [['↵'], REVEAL],
      [['C'], 'Clear finished jobs'],
      [['Esc'], 'Close'],
    ],
  },
];

/** After the handoff's groups: Preferences' Keys (FR-KEY-06), and Help (FR-HELP-03). */
const KEYS_GROUP = {
  t: 'KEYS',
  rows: [
    [['j', 'k'], 'Choose an action (also ↑ ↓)'],
    [['↵'], 'Change its key: press the new one'],
    [['⌫'], 'Back to the preset’s key'],
    [['/'], 'Search the actions'],
  ],
};
const SELECTION_GROUP = {
  t: 'SELECTION',
  rows: [
    [['⇧', '←', '⇧', '→'], 'Select the frames either side too'],
    [['⇧', '↑', '⇧', '↓'], 'By a strip'],
    [['⇧', 'Home', '⇧', 'End'], 'To the first or last frame'],
    [['↵', 'Space', 'X'], 'Accept, toggle or skip them all, as one change'],
    [['Esc'], 'One frame again'],
  ],
};
const HELP_GROUP = {
  t: 'HELP',
  rows: [
    [['F1'], 'Help, About, the flat-field guide'],
    [['j', 'k'], 'Choose (also ↑ ↓)'],
    [['↵'], 'Open it'],
  ],
};
