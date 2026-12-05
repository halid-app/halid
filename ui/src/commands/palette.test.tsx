// The palette has every command a key reaches here, with its title and key, and nothing that wouldn't run (FR-KEY-09).
import { act, render } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { App } from '../App';
import { createMockBackend } from '../backend/mock';
import { REVEAL } from '../domain/exportJobs';
import { keyLabel } from '../keys/describe';
import { resolve } from '../keys/dispatcher';
import { activeKeymap, KEYMAPS } from '../keys/keymap';
import { stateScopes } from '../keys/scopes';
import { libraryRolls } from '../store/data';
import { startSession } from '../store/session';
import { d, openEdit, press, s, settle } from '../test/edit';
import { commandIds, commandTitle, isEnabled, releaseOf, runCommand } from './index';
import { filterPalette, itemKey, paletteContext, paletteItems } from './palette';

const NOT_OFFERED = new Set([
  'palette.open',
  'nav.back',
  'focus.next',
  'focus.previous',
  'view.halfPageDown',
  'view.halfPageUp',
]);

const items = () => paletteItems(paletteContext(s(), d()));

/** The entries listed that wouldn't run if chosen now. */
const refused = () =>
  items()
    .filter((i) => !isEnabled(i.command, i.args))
    .map((i) => i.label);

/** What a key reaches here without arguments that the palette lacks. */
function missing(): string[] {
  const offered = new Set(items().map((i) => i.command));
  const scopes = stateScopes({ ...s(), overlay: null });
  return [
    ...new Set(
      activeKeymap()
        .filter((b) => b.hint && b.args === undefined && !releaseOf(b.command))
        .filter((b) => {
          const found = resolve([...b.keys], scopes);
          return found?.kind === 'bound' && found.binding === b && isEnabled(b.command, b.args);
        })
        .map((b) => b.command)
        .filter((c) => !offered.has(c) && !NOT_OFFERED.has(c)),
    ),
  ];
}

describe('the command palette has every command a key reaches, and only what runs', () => {
  it('in Review', async () => {
    await s().openScan('cs', 15);
    render(<App />);
    await settle();
    expect(missing()).toEqual([]);
    expect(refused()).toEqual([]);
  });

  it('in Edit, its geometry and view keys among them, each with its title and key', async () => {
    await openEdit();
    expect(missing()).toEqual([]);
    expect(refused()).toEqual([]);
    const found = (label: string) => items().find((i) => i.label === label);
    for (const label of ['Accept frame', 'Crop mode', 'Rotate 90° left', 'Flip horizontal', 'Clipping warnings'])
      expect(found(label) && keyLabel(found(label)!.command), label).toBeTruthy();
  });

  it('in a mode', async () => {
    await openEdit();
    await press('KeyC');
    expect(missing()).toEqual([]);
    expect(refused()).toEqual([]);
    expect(items().some((i) => i.command === 'mode.apply')).toBe(true);
  });

  it('in the library, on the roll page and in the import', async () => {
    render(<App />);
    await settle();
    expect(missing()).toEqual([]);
    expect(refused()).toEqual([]);
    s().openRoll(s().rollId ?? d().order[0]);
    await settle();
    expect(s().screen).toBe('roll');
    expect(missing()).toEqual([]);
    expect(refused()).toEqual([]);
    await press('Ctrl+KeyI');
    expect(s().screen).toBe('import');
    expect(missing()).toEqual([]);
    expect(refused()).toEqual([]);
  });

  it('offers what a key reaches: the frame’s undo in Edit, the mode’s in a mode once it has a step', async () => {
    await openEdit();
    const histories = ['frame.undo', 'frame.redo', 'mode.undo', 'mode.redo', 'library.undo', 'library.redo'];
    const undo = () =>
      items()
        .filter((i) => histories.includes(i.command))
        .map((i) => i.command);
    expect(undo()).toEqual(['frame.undo', 'frame.redo']);
    await press('Shift+KeyC');
    expect(s().mode?.kind).toBe('corners');
    // Nothing to undo in the mode yet: its key does nothing, and the palette offers none (#358).
    expect(undo()).toEqual([]);
    await press('ArrowRight');
    expect(undo()).toEqual(['mode.undo']);
    await press('Ctrl+KeyZ');
    expect(undo()).toEqual(['mode.redo']);
    await press('Escape');
    // Held for as long as it acts: not one to run from a list.
    expect(items().some((i) => i.command === 'view.before')).toBe(false);
  });

  it('offers no change to a frame in Review: no undo, no paste, no sync (FR-LAB-20)', async () => {
    await s().openScan('cs', 15);
    render(<App />);
    await settle();
    const edits = [
      'frame.undo',
      'frame.redo',
      'library.undo',
      'library.redo',
      'frame.reset',
      'frame.resetCorrections',
      'frame.copyPrevious',
      'frame.applyToRemaining',
      'frame.pasteChoose',
      'select.sync',
      'geometry.toSelection',
      'geometry.toRoll',
    ];
    expect(items().filter((i) => edits.includes(i.command))).toEqual([]);
    // Accepting and skipping stay (§5.3).
    expect(items().some((i) => i.command === 'frame.accept')).toBe(true);
  });

  it('offers Sync selection and Crop and rotation to the selected frames only with several selected (#298)', async () => {
    const several = ['select.sync', 'geometry.toSelection'];
    await openEdit();
    expect(items().filter((i) => several.includes(i.command))).toEqual([]);
    await press('KeyZ');
    await press('Shift+ArrowRight');
    await press('KeyZ');
    expect(s().screen).toBe('detail');
    expect(
      items()
        .filter((i) => several.includes(i.command))
        .map((i) => i.label),
    ).toEqual(['Sync selection', 'Crop and rotation to the selected frames']);
    expect(refused()).toEqual([]);
  });

  it('lists a command once: the entry by hand wins', async () => {
    render(<App />);
    await settle();
    const exports = items().filter((i) => i.command === 'export.open');
    expect(exports.map((i) => i.label)).toEqual(['Export…']);
  });
});

describe('an empty library', () => {
  it('has the palette too, by : and Ctrl K: import, preferences and help need no roll', async () => {
    await startSession(() => createMockBackend({ fresh: true }));
    render(<App />);
    await settle();
    if (s().overlay) await press('Escape'); // the first-run welcome
    for (const key of ['Shift+Semicolon', 'Ctrl+KeyK']) {
      await press(key);
      expect(document.querySelector('[data-component="CommandPalette"]'), key).toBeTruthy();
      await press('Escape');
    }
    expect(items().map((i) => i.command)).toEqual(expect.arrayContaining(['import.open', 'prefs.open', 'help.open']));
  });
});

describe('on the library, the roll on show is the selected one', () => {
  it('so Export and the palette’s Remove act on it, not on the roll opened last (FR-KEY-09)', async () => {
    render(<App />);
    await settle();
    s().openRoll('pt');
    await press('Ctrl+KeyL');
    expect(s().screen).toBe('library');
    await press('KeyJ');
    await press('KeyJ');
    const selected = libraryRolls()[s().libSel];
    expect(selected.id).not.toBe('pt');
    await press('Ctrl+KeyE');
    expect([s().overlay, s().exportPlan?.roll]).toEqual(['export', selected.id]);
    await press('Escape');
    const remove = items().find((i) => i.command === 'roll.remove');
    expect(remove?.label).toBe(`Remove ${selected.name} from library…`);
    await press('Shift+Semicolon');
    s().setPaletteQuery('remove from library');
    await press('Enter');
    await settle();
    expect([s().screen, s().overlay, s().removing]).toEqual(['library', 'remove', selected.id]);
  });
});

describe('a command has one name', () => {
  /** Every entry, wherever it's offered. */
  const everything = () => {
    const ctx = paletteContext(s(), d());
    return paletteItems({ ...ctx, scopes: [...ctx.scopes, 'scan', 'edit', 'mode'], runs: () => true });
  };
  /** The names listed more than once here. */
  const twice = () => {
    const labels = items().map((i) => i.label);
    return labels.filter((l, i) => labels.indexOf(l) !== i);
  };

  it('the palette says its title: only an entry with arguments says what they are', async () => {
    render(<App />);
    await settle();
    expect(everything().filter((i) => i.args === undefined && i.label !== commandTitle(i.command))).toEqual([]);
  });

  it('a toggle named by what it gives carries that as its argument', async () => {
    render(<App />);
    await settle();
    const density = () => items().find((i) => i.command === 'prefs.invertDensity')!;
    expect(density().label).toBe('+D makes the picture lighter');
    await act(async () => void runCommand('prefs.invertDensity', density().args as { invert: boolean }));
    await settle();
    expect(d().preferences?.steps.invertDensity).toBe(true);
    expect(density().label).toBe('+D makes the picture darker');
  });

  it('and finds it by another word for it', async () => {
    render(<App />);
    await settle();
    const first = (q: string) => filterPalette(items(), q, 'library')[0]?.command;
    expect([first('keyboard'), first('shortcut sheet'), first('third-party'), first('setups')]).toEqual([
      'shortcuts.toggle',
      'shortcuts.toggle',
      'help.licences',
      'setups.open',
    ]);
  });

  it('and no two entries share one, in the library, on the roll page, in Review and in Edit', async () => {
    render(<App />);
    await settle();
    expect(twice()).toEqual([]);
    s().openRoll('pt');
    await settle();
    expect(twice()).toEqual([]);
    await openEdit();
    expect(twice()).toEqual([]);
    await press('KeyZ');
    expect(s().screen).toBe('scan');
    expect(twice()).toEqual([]);
  });
});

describe('the palette reaches what has no key (FR-KEY-09)', () => {
  /** A dialog's own buttons, which Tab reaches inside it, and Copy and Paste, which are the clipboard's keys. */
  const ELSEWHERE = new Set([
    'export.fix',
    'relink.importInstead',
    'importSettings.keep',
    'importSettings.openRoll',
    'keymap.resetAll',
    'frame.copySettings',
    'frame.paste',
  ]);
  const first = (q: string) => filterPalette(items(), q, s().screen)[0];

  it('lists every command with no key, wherever it would run', async () => {
    render(<App />);
    await settle();
    const keyed = new Set(Object.values(KEYMAPS).flatMap((keymap) => keymap.map((b) => b.command)));
    const ctx = paletteContext(s(), d());
    const anywhere = [...ctx.scopes, 'scan', 'edit', 'mode', 'review', 'import', 'importSetup'] as const;
    const listed = new Set(
      paletteItems({ ...ctx, offline: true, scopes: anywhere, runs: () => true }).map((i) => i.command),
    );
    expect(commandIds().filter((c) => !keyed.has(c) && !listed.has(c) && !ELSEWHERE.has(c))).toEqual([]);
  });

  it('in Edit, the Frame tab’s buttons by their words, Use as frame reference saying what it will do', async () => {
    await openEdit();
    expect([first('detect')?.command, first('reset to detected')?.command]).toEqual([
      'edit.detectAgain',
      'edit.resetCrop',
    ]);
    // Only a frame whose corners were placed by hand teaches.
    expect(first('teach')).toBeUndefined();
    await press('Shift+KeyC');
    await press('ArrowRight');
    await press('Enter');
    expect(first('teach')?.label).toBe('Use as frame reference');
    await act(async () => void runCommand('frame.teachRoll', first('teach')!.args as { teach: boolean }));
    await settle();
    expect(first('teach')?.label).toBe('Stop using as frame reference');
    expect(refused()).toEqual([]);
  });

  it('on a damaged scan’s roll, its Start over… and its settings in the folder', async () => {
    await startSession(() => createMockBackend({ damaged: true }));
    render(<App />);
    await settle();
    expect(first('start over')).toBeUndefined();
    s().openRoll('cs');
    await settle();
    expect([first('start over')?.command, first(REVEAL)?.command]).toEqual(['roll.startOver', 'roll.revealSettings']);
  });
});

describe('with nothing typed', () => {
  const shown = () => filterPalette(items(), '', s().screen).map((i) => i.command);

  it('lists Preferences and Help last, on every page', async () => {
    render(<App />);
    await settle();
    const ends = () => shown().slice(-11);
    const last = ['prefs.open', 'keymap.open', 'help.open', 'guide.open', 'help.report', 'app.copyDiagnostics'];
    expect(ends()).toEqual(expect.arrayContaining(last));
    s().openRoll('pt');
    await settle();
    expect(ends()).toEqual(expect.arrayContaining(last));
    await openEdit();
    expect(ends()).toEqual(expect.arrayContaining(last));
    // The key map's settings are found by searching.
    expect(shown()).not.toContain('prefs.setKeys');
  });
});

describe('the palette', () => {
  it('keys each row apart, and says when nothing matches', async () => {
    render(<App />);
    await settle();
    const keys = items().map(itemKey);
    expect(new Set(keys).size).toBe(keys.length);
    await press('Shift+Semicolon');
    await act(async () => s().setPaletteQuery('xyzzy'));
    const palette = document.querySelector('[data-component="CommandPalette"]')!;
    expect(palette.querySelector('[data-part="nothing"]')?.textContent).toBe('No command matches “xyzzy”');
    expect(palette.textContent).not.toContain('0 / 0');
  });
});
