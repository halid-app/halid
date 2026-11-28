// The palette has every command a key reaches here, with its title and key, and nothing that wouldn't run (FR-KEY-09).
import { render } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { App } from '../App';
import { createMockBackend } from '../backend/mock';
import { keyLabel } from '../keys/describe';
import { resolve } from '../keys/dispatcher';
import { activeKeymap } from '../keys/keymap';
import { stateScopes } from '../keys/scopes';
import { libraryRolls } from '../store/data';
import { startSession } from '../store/session';
import { d, openEdit, press, s, settle } from '../test/edit';
import { isEnabled, releaseOf } from './index';
import { paletteContext, paletteItems } from './palette';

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
    const undo = () =>
      items()
        .filter((i) => i.label === 'Undo' || i.label === 'Redo')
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
    expect([s().screen, s().rollId, s().overlay]).toEqual(['roll', selected.id, 'remove']);
  });
});
