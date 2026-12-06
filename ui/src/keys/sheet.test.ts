// The shortcut sheet by context (FR-KEY-03): where `?` is pressed, its keys come first; it can be searched.
import { describe, expect, it } from 'vitest';
import { useData } from '../store/data';
import { writeKeysAsMac } from './platform';
import { SCREEN_SCOPES, type Scope } from './scopes';
import { sheetFor, shortcutSheet, type SheetGroup } from './sheet';

const UNDO = 'Undo / redo  ·  in Review, an accept or skip  ·  in the library, a deleted variant';
const titles = (gs: { title: string }[]) => gs.map((g) => g.title);
const labels = (gs: { rows: { label: string }[] }[]) => gs.flatMap((g) => g.rows.map((r) => r.label));
const group = (gs: { title: string; rows: { label: string }[] }[], title: string) =>
  gs.find((g) => g.title === title)?.rows.map((r) => r.label);

describe('the shortcut sheet by context (FR-KEY-03)', () => {
  it('in Review: moving and accepting first; the changes, which are Edit’s, after (FR-LAB-20)', () => {
    const { here, others } = sheetFor(SCREEN_SCOPES.scan);
    expect(titles(here).slice(0, 2)).toEqual(['ACCEPT & MOVE', 'VIEW']);
    // Review changes no frame: the steps, ⌫, = and carrying steps on are Edit's; its undo takes back accepts and skips.
    expect(group(here, 'CORRECTIONS · EDIT')).toBeUndefined();
    expect(group(others, 'CORRECTIONS · EDIT')).toEqual(group(shortcutSheet(), 'CORRECTIONS · EDIT'));
    expect(group(here, 'ACCEPT & MOVE')).not.toContain('Apply steps to remaining frames');
    expect(group(others, 'ACCEPT & MOVE')).toEqual(['Apply steps to remaining frames']);
    expect(labels(here)).toContain(UNDO);
    expect(titles(here)).not.toContain('CROP MODE');
  });

  it('in Edit: the corrections whole, with the coarse modifier, and the geometry', () => {
    const { here } = sheetFor(SCREEN_SCOPES.detail);
    expect(group(here, 'CORRECTIONS · EDIT')).toEqual(group(shortcutSheet(), 'CORRECTIONS · EDIT'));
    expect(titles(here)).toContain('EDIT · VIEW & GEOMETRY');
    expect(titles(here)).not.toContain('ROLL PAGE');
  });

  it('in the library: its keys, not the roll page’s or the import’s', () => {
    const { here } = sheetFor(SCREEN_SCOPES.library);
    const keys = group(here, 'LIBRARY · ROLL · IMPORT · REVIEW')!;
    expect(keys).toContain('Open scanning');
    expect(keys).not.toContain('Edit roll fields (roll page)');
    expect(keys).not.toContain('Previous step (import)');
  });

  it('in the library, on a sleeve page and on a roll page: their undo with their keys (#687)', () => {
    for (const context of [
      SCREEN_SCOPES.library,
      ['sleeve', 'libraryPages', 'global'] satisfies Scope[],
      SCREEN_SCOPES.roll,
    ])
      expect(group(sheetFor(context).here, 'GO')).toContain(UNDO);
    expect(group(sheetFor(SCREEN_SCOPES.import).others, 'GO')).toContain(UNDO);
  });

  it('on the roll page: the roll page’s keys', () => {
    const { here } = sheetFor(SCREEN_SCOPES.roll);
    expect(group(here, 'ROLL PAGE')).toEqual(group(shortcutSheet(), 'ROLL PAGE'));
    expect(labels(here)).toContain('Edit roll fields (roll page)');
  });

  it('in a dialog: the dialog’s keys first, the file name’s brace with them', () => {
    const { here } = sheetFor(['dialog.export', 'dialog', 'global']);
    expect(titles(here)[0]).toBe('EXPORT');
    expect(group(here, 'EXPORT')).toEqual([
      'Dialog: show / hide the settings',
      'Dialog: whole roll ↔ this frame',
      'Dialog: export, as its main button says',
      'Dialog: export every frame that isn’t skipped',
      'Dialog: export all, skipped frames included',
      'File name: list the tokens',
    ]);
  });

  it('in a mode: crop mode’s and the corners’ keys', () => {
    expect(titles(sheetFor(['mode', 'global']).here)).toEqual(['CROP MODE', 'CORNERS · SAMPLING']);
  });

  it('keeps every row: here, or with the others', () => {
    for (const context of [SCREEN_SCOPES.scan, SCREEN_SCOPES.detail, ['mode', 'global'] satisfies Scope[], []]) {
      const { here, others } = sheetFor(context);
      expect(labels(here).length + labels(others).length).toBe(labels(shortcutSheet()).length);
    }
  });

  it('keeps each key’s caps together, for the page to keep on one line (#330)', () => {
    const caps = (title: string, label: string) =>
      shortcutSheet()
        .find((g) => g.title === title)!
        .rows.find((r) => r.label === label)!.caps;
    expect(caps('GO', UNDO)).toEqual([
      ['Ctrl', 'Z'],
      ['Ctrl', '⇧', 'Z'],
    ]);
    expect(caps('SELECTION', 'To the first or last frame')).toEqual([
      ['⇧', 'Home'],
      ['⇧', 'End'],
    ]);
    // Keys that read together are one: under the same modifier, and a range.
    expect(caps('EDIT · VIEW & GEOMETRY', 'Zoom in / out')).toEqual([['Ctrl', '=', '−']]);
    expect(caps('EDIT · CONTROLS', 'Coarse steps')).toEqual([['⇧', '↑', '↓']]);
    expect(caps('EDIT · CONTROLS', 'Tabs: Lab Base Levels Frame Export')).toEqual([['1', '…', '5']]);
    writeKeysAsMac(true);
    try {
      expect(caps('GO', UNDO)).toEqual([
        ['⌘', 'Z'],
        ['⌘', '⇧', 'Z'],
      ]);
    } finally {
      writeKeysAsMac(false);
    }
  });

  describe('a row for an action each place runs as its own command, rebound in one place (#725)', () => {
    const rebind = (scope: Scope, command: string, keys: string) =>
      useData.setState({ keymap: [{ preset: 'letters', scope, command, keys: [keys] }] });
    const caps = (gs: SheetGroup[], label: string) =>
      gs
        .flatMap((g) => g.rows)
        .find((r) => r.label === label)
        ?.caps.map((c) => c.join(' '));

    it('becomes a row for each place, with that place’s keys', () => {
      rebind('edit', 'frame.redo', 'Ctrl+Alt+Shift+NumEnter');
      const { here, others } = sheetFor(SCREEN_SCOPES.library);
      expect([...labels(here), ...labels(others)]).not.toContain(UNDO);
      expect(caps(here, 'Undo / redo a deleted variant (library)')).toEqual(['Ctrl Z', 'Ctrl ⇧ Z']);
      expect(caps(others, 'Undo / redo an accept or skip (Review)')).toEqual(['Ctrl Z', 'Ctrl ⇧ Z']);
      expect(caps(others, 'Undo / redo on this frame (Edit)')).toEqual(['Ctrl Z', 'Ctrl Alt ⇧ Num Enter']);
      expect(caps(sheetFor(SCREEN_SCOPES.detail).here, 'Undo / redo on this frame (Edit)')).toEqual([
        'Ctrl Z',
        'Ctrl Alt ⇧ Num Enter',
      ]);
    });

    it('says the keys of each place for the layouts and the arrows too', () => {
      rebind('library', 'library.toggleView', 'Shift+V');
      expect(caps(sheetFor(SCREEN_SCOPES.library).here, 'Library layout: strips ↔ sleeves')).toEqual(['⇧ V']);
      expect(caps(sheetFor(SCREEN_SCOPES.scan).here, 'Review layout: overview → strip → single')).toEqual(['V']);
      rebind('roll', 'roll.down', 'm');
      expect(caps(sheetFor(SCREEN_SCOPES.roll).here, 'Down / up (roll page, same as ↑)')).toEqual(['m', 'k']);
      expect(caps(sheetFor(SCREEN_SCOPES.library).here, 'Down / up (library, same as ↓ ↑)')).toEqual(['j', 'k']);
    });
  });

  it('is searched by action or by key, every word', () => {
    const find = (q: string) =>
      labels([...sheetFor(SCREEN_SCOPES.detail, q).here, ...sheetFor(SCREEN_SCOPES.detail, q).others]);
    expect(find('zoom')).toEqual([
      'Zoom in / out',
      'Zoom to fit',
      'Zoom 100%',
      'Pan when zoomed (⇧ further)',
      'Zoom in / out',
    ]);
    expect(find('ctrl e')).toContain('Export… (the variant open or selected · in the library, the roll’s pick)');
    expect(find('ctrl e')).not.toContain('Crop mode');
    expect(find('nothing like this')).toEqual([]);
  });
});
