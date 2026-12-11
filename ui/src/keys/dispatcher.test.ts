// Keyboard behaviour through the real key map, dispatcher and stores, on the mock backend (the real core).
import { afterEach, describe, expect, it, vi } from 'vitest';
import { backend, CommandFailure } from '../backend';
import { EXPORT_MS, READ_MS } from '../backend/mock';
import { runCommand } from '../commands';
import { paletteContext, paletteItems, visiblePalette } from '../commands/palette';
import { curRoll, useApp } from '../store/app';
import { importProgress } from '../store/import';
import { useData } from '../store/data';
import { giveFocus } from '../store/dom';
import { stopIfLate } from '../test/late';
import { chordFromEvent } from './chord';
import { listenForClipboard } from './clipboard';
import { onBlur, onKeyDown, onKeyUp, resolve } from './dispatcher';
import { activeScopes } from './scopes';

const KEYS: Record<string, string> = {
  Enter: 'Enter',
  Space: ' ',
  Escape: 'Escape',
  Backspace: 'Backspace',
  Equal: '=',
  BracketLeft: '[',
  BracketRight: ']',
  ArrowUp: 'ArrowUp',
  ArrowDown: 'ArrowDown',
  ArrowLeft: 'ArrowLeft',
  ArrowRight: 'ArrowRight',
  Backslash: '\\',
  NumpadAdd: '+',
  NumpadSubtract: '-',
  NumpadDecimal: '.',
  NumpadMultiply: '*',
  NumpadDivide: '/',
  NumpadEnter: 'Enter',
};

/** Until the backend is idle and the UI has applied what came back. */
async function settle() {
  stopIfLate();
  await backend().idle();
  // A macrotask: every chained continuation of the actions has run by then.
  if (vi.isFakeTimers()) await vi.advanceTimersByTimeAsync(0);
  else await new Promise((r) => setTimeout(r, 0));
}

/** Press a key by physical code, e.g. "KeyQ", "Shift+Enter", "Ctrl+KeyZ", and wait for what it does. */
async function press(combo: string) {
  stopIfLate();
  const parts = combo.split('+');
  const code = parts.pop()!;
  const shift = parts.includes('Shift');
  const ctrl = parts.includes('Ctrl');
  const letter = /^Key([A-Z])$/.exec(code)?.[1];
  const digit = /^(?:Digit|Numpad)(\d)$/.exec(code)?.[1];
  const key = letter ? (shift ? letter : letter.toLowerCase()) : (digit ?? KEYS[code] ?? code);
  const init = { key, code, shiftKey: shift, ctrlKey: ctrl, bubbles: true, cancelable: true };
  onKeyDown(new KeyboardEvent('keydown', init));
  onKeyUp(new KeyboardEvent('keyup', init));
  await settle();
}
const pressKey = (key: string, code: string) => onKeyDown(new KeyboardEvent('keydown', { key, code }));

const s = () => useApp.getState();
const d = () => useData.getState();
const frame = (i = s().active) => d().frames[d().open!.frameIds[i]];
const states = () => d().open!.frameIds.map((id) => d().frames[id].edit.state);
const variants = (roll: string, scan: string) =>
  d()
    .rolls[roll].scans.find((x) => x.id === scan)!
    .summary!.variants.map((v) => v.name);

/** Open CineStill frame 16 (index 15, CORRECTED D+2 M−1), in Review or Edit. */
async function openCineStill(screen: 'scan' | 'detail' = 'scan') {
  await s().openScan('cs', 15);
  useApp.setState({ screen });
}

afterEach(() => {
  vi.useRealTimers();
  onBlur(); // no held keys or half-typed sequences carry over
});

describe('Review', () => {
  it('correction keys never edit in Review: they point to Edit', async () => {
    await openCineStill();
    await press('KeyW');
    await press('KeyU');
    expect(frame().edit.lab).toMatchObject({ d: 2, c: 0 });
    expect(s().status).toBe('Review — press Z to edit frame 16');
  });

  it('the reminder names the key that goes to Edit, rebound too (FR-KEY-06)', async () => {
    useData.setState({ keymap: [{ preset: 'letters', scope: 'scan', command: 'view.toggleEdit', keys: ['Y'] }] });
    await openCineStill();
    await press('KeyW');
    expect(s().status).toBe('Review — press Y to edit frame 16');
  });

  it('j, k and l still move in Review: they are colour keys only in Edit', async () => {
    await openCineStill();
    const before = frame(16).edit.lab;
    await press('KeyL');
    expect(s().active).toBe(16);
    await press('KeyK');
    expect(s().active).toBe(10);
    expect(frame(16).edit.lab).toEqual(before);
  });

  it('in Review, Enter accepts the frame in place', async () => {
    await openCineStill();
    await press('Enter');
    expect(frame().edit.state).toBe('accepted');
    expect(s().active).toBe(15);
  });

  it('in Review, Space toggles accepted in place', async () => {
    await openCineStill();
    await press('Space');
    expect(frame().edit.state).toBe('accepted');
    expect(s().active).toBe(15);
    await press('Space');
    expect(frame().edit.state).toBe('corrected');
  });

  it('in Review, X skips in place; X again unskips', async () => {
    await openCineStill();
    await press('KeyX');
    expect(frame(15).edit.state).toBe('skipped');
    expect(s().active).toBe(15);
    await press('KeyX');
    expect(frame(15).edit.state).toBe('corrected');
  });

  it('Enter accepts a skipped frame', async () => {
    await openCineStill();
    await press('KeyX');
    await press('Enter');
    expect(frame(15).edit.state).toBe('accepted');
  });

  it('⇧↵ accepts the strip and jumps to the next one', async () => {
    await openCineStill();
    await press('Shift+Enter');
    expect(states().slice(12, 18)).toEqual(Array(6).fill('accepted'));
    expect(s().active).toBe(18);
  });

  it('changes no frame: ⌫, =, carrying steps on and pasting point to Edit, and undo takes back only decisions (FR-LAB-20)', async () => {
    await openCineStill('detail');
    await press('KeyW'); // D+3, a change to undo
    await press('KeyZ');
    expect(s().screen).toBe('scan');
    const edits = () => d().open!.frameIds.map((id) => d().frames[id].edit);
    const before = edits();
    await press('Ctrl+KeyZ');
    expect(edits()).toEqual(before);
    expect(s().status).toBe('Review undoes only accepts and skips — press Z to undo in Edit');
    for (const key of ['Backspace', 'Ctrl+Backspace', 'Equal', 'Ctrl+Shift+Enter', 'Ctrl+Shift+KeyV']) {
      useApp.setState({ status: null });
      await press(key);
      expect(edits(), key).toEqual(before);
      expect([s().screen, s().overlay, s().status], key).toEqual(['scan', null, 'Review — press Z to edit frame 16']);
    }
    // In Edit the same key undoes.
    await press('KeyZ');
    await press('Ctrl+KeyZ');
    expect(frame().edit.lab.d).toBe(2);
  });

  it('changes no geometry: crop, corners, rotate and the whole scan’s flip and turn point to Edit (FR-LAB-20)', async () => {
    await openCineStill();
    const before = d().frames;
    for (const key of ['KeyC', 'Shift+KeyC', 'BracketLeft', 'BracketRight', 'Shift+KeyH', 'Shift+BracketRight']) {
      useApp.setState({ status: null });
      await press(key);
      expect(d().frames, key).toEqual(before);
      expect([s().screen, s().mode, s().status], key).toEqual(['scan', null, 'Review — press Z to edit frame 16']);
    }
    // H is Review's step back, not Edit's flip.
    await press('KeyH');
    expect([s().active, d().frames]).toEqual([14, before]);
  });

  it('offers none of the frame’s changes from elsewhere either: the palette, Paste', async () => {
    await openCineStill('detail');
    await press('KeyW');
    useApp.setState({ screen: 'scan' });
    const edits = new Set(['frame.undo', 'frame.reset', 'frame.copyPrevious', 'frame.applyToRemaining', 'frame.paste']);
    expect(
      paletteItems(paletteContext(s(), d())).filter((i) => edits.has(i.command) || i.command === 'geometry.toRoll'),
    ).toEqual([]);
    const stop = listenForClipboard();
    useApp.setState({ status: null });
    window.dispatchEvent(new Event('paste', { cancelable: true }));
    stop();
    await settle();
    expect(s().status).toBe('Review — press Z to edit frame 16');
    expect(frame().edit.lab.d).toBe(3);
  });

  it('↑↓ and j k move by strip; h l by frame; Home/End', async () => {
    await openCineStill();
    await press('KeyJ');
    expect(s().active).toBe(21);
    await press('ArrowUp');
    expect(s().active).toBe(15);
    await press('KeyH');
    expect(s().active).toBe(14);
    await press('End');
    expect(s().active).toBe(35);
    await press('Home');
    expect(s().active).toBe(0);
  });

  it('the cursor is saved: reopening the scan returns to it (FR-DATA-04)', async () => {
    await openCineStill();
    await press('KeyJ');
    s().goLibrary();
    await press('KeyO');
    expect([s().screen, s().active]).toEqual(['scan', 21]);
  });

  it('V cycles overview → strip → single, and paging follows the layout', async () => {
    await openCineStill();
    await press('KeyV');
    expect(s().reviewMode).toBe('strip');
    await press('KeyJ'); // 3 frames per page on 35mm
    expect(s().active).toBe(18);
    await press('KeyV');
    await press('KeyJ');
    expect(s().reviewMode).toBe('single');
    expect(s().active).toBe(19);
    await press('KeyV');
    expect(s().reviewMode).toBe('grid');
  });

  it('B cycles the surround of the current view only', async () => {
    await openCineStill();
    await press('KeyB');
    expect([s().surroundReview, s().surroundEdit]).toEqual(['dark', 'black']);
    await press('KeyZ');
    await press('KeyB');
    await press('KeyB');
    expect([s().surroundReview, s().surroundEdit]).toEqual(['dark', 'mid']);
  });

  it('holding \\ shows the before image until the key is released', async () => {
    await openCineStill();
    onKeyDown(new KeyboardEvent('keydown', { key: '\\', code: 'Backslash' }));
    expect(s().before).toBe(true);
    onKeyUp(new KeyboardEvent('keyup', { key: '\\', code: 'Backslash' }));
    expect(s().before).toBe(false);
  });
});

describe('Edit', () => {
  it('W/S E/D R/F (tone) and U/J I/K O/L (colour) step by position; Shift ×4; +D is darker', async () => {
    await openCineStill('detail');
    await press('KeyW'); // +D
    await press('Shift+KeyU'); // +C ×4
    await press('KeyK'); // −M
    await press('KeyE'); // +K
    await press('KeyR'); // +S
    expect(frame().edit.lab).toEqual({ d: 3, c: 4, m: -2, y: 0, k: 1, s: 1 });
    expect(frame().edit.state).toBe('corrected');
  });

  it('a render follows every change: the histogram is the new settings’', async () => {
    await openCineStill('detail');
    const before = frame().stats!.ev;
    await press('Shift+KeyW');
    expect(frame().stats!.ev).toBeLessThan(before);
  });

  it('C/M/Y and S are refused on B&W rolls, and say why', async () => {
    await s().openScan('hp', 4);
    useApp.setState({ screen: 'detail' });
    await press('KeyU');
    expect(frame().edit.lab.c).toBe(0);
    expect(s().status).toBe('A B&W roll has no colour');
    useApp.setState({ status: null });
    await press('KeyR');
    expect(frame().edit.lab.s).toBe(0);
    expect(s().status).toBe('A B&W roll has no colour');
  });

  it('1–5 switch the Edit tabs', async () => {
    await openCineStill('detail');
    await press('Digit3');
    expect(s().detailTab).toBe('Levels');
    await press('Digit5');
    expect(s().detailTab).toBe('Export');
  });

  it('in Edit, Enter accepts and the next frame comes up; X skips and moves on too, unskipping stays (FR-LAB-06)', async () => {
    await openCineStill('detail');
    await press('Enter');
    expect([frame(15).edit.state, s().active]).toEqual(['accepted', 16]);
    await press('KeyX');
    expect([frame(16).edit.state, s().active]).toEqual(['skipped', 17]);
    // Back on the skipped frame, X unskips it and stays: it's open to work on.
    await press('ArrowLeft');
    await press('KeyX');
    expect([frame(16).edit.state, s().active]).toEqual(['auto', 16]);
    // Space toggles in place in Edit too: it isn't a decision to move on from.
    await press('Space');
    expect(s().active).toBe(16);
    // The last frame stays where it is.
    s().go(d().open!.frameIds.length - 1);
    const last = s().active;
    await press('Enter');
    expect([frame(last).edit.state, s().active]).toEqual(['accepted', last]);
  });

  it('in Edit, the next frame comes up at once: a key pressed straight after Enter is its', async () => {
    await openCineStill('detail');
    // Accept, then skip, before the first is answered: a fast hand.
    s().accept();
    s().skip();
    await settle();
    expect([frame(15).edit.state, frame(16).edit.state, s().active]).toEqual(['accepted', 'skipped', 17]);
  });

  it('in Edit, an accept the backend refuses comes back to its frame', async () => {
    await openCineStill('detail');
    vi.spyOn(backend(), 'call').mockRejectedValueOnce(new CommandFailure({ type: 'offline', scan: 'cs' }));
    s().accept();
    expect(s().active).toBe(16);
    await settle();
    expect([s().active, frame(15).edit.state]).toEqual([15, 'corrected']);
  });

  it("Ctrl ⇧↵ applies the frame's steps to the remaining frames", async () => {
    await openCineStill('detail');
    await press('Ctrl+Shift+Enter');
    const rest = d().open!.frameIds.slice(16);
    expect(rest.every((id) => d().frames[id].edit.lab.d === 2 && d().frames[id].edit.lab.m === -1)).toBe(true);
    expect(s().status).toBe("Applied frame 16's steps to 20 frames · Ctrl Z undoes");
  });

  it('= copies the previous frame, ⌫ resets to auto, and each says what it did', async () => {
    await openCineStill('detail');
    s().go(16);
    await press('Equal');
    expect(frame().edit.lab).toMatchObject({ d: 2, m: -1 });
    expect(s().status).toBe("Frame 17 has frame 16's steps now: D+2 M−1 · Ctrl Z undoes");
    await press('Equal');
    expect(s().status).toBe("Frame 17 has frame 16's steps already");
    await press('Backspace');
    expect(frame().edit).toMatchObject({ state: 'auto', lab: { d: 0, m: 0 } });
    expect(s().status).toBe("Frame 17's steps back to auto · Ctrl Z undoes");
    await press('Backspace');
    expect(s().status).toBe("Frame 17's steps are at auto already");
    s().go(0);
    await press('Equal');
    expect(s().status).toBe('Frame 1 has no frame before it');
  });

  it('Ctrl Z undoes corrections and states, Ctrl ⇧Z redoes them', async () => {
    await openCineStill('detail');
    await press('KeyW');
    await press('Enter');
    expect(s().active).toBe(16);
    // Right after the accept moved on, Ctrl Z takes it back, on the frame it was made on, and goes back there.
    await press('Ctrl+KeyZ');
    expect([s().active, frame(15).edit.state, s().status]).toEqual([15, 'corrected', 'Undid accept on frame 16']);
    // Then the frame's own history.
    await press('Ctrl+KeyZ');
    expect([frame(15).edit.lab.d, s().status]).toEqual([2, 'Undid D+1 on frame 16']);
    await press('Ctrl+Shift+KeyZ');
    expect([frame(15).edit.lab.d, s().status]).toEqual([3, 'Redid D+1 on frame 16']);
    await press('Ctrl+Shift+KeyZ');
    await press('Ctrl+Shift+KeyZ');
    expect([frame(15).edit.state, s().status]).toEqual(['accepted', 'Nothing to redo on frame 16']);
  });

  it('a skip that moved on is taken back from the next frame, its own changes left (FR-LAB-11)', async () => {
    await openCineStill('detail');
    await press('ArrowRight');
    await press('KeyW'); // frame 17's own change
    await press('ArrowLeft');
    await press('KeyX');
    expect(s().active).toBe(16);
    await press('Ctrl+KeyZ');
    expect([s().active, frame(15).edit.state, frame(16).edit.lab.d, s().status]).toEqual([
      15,
      'corrected',
      frame(16).edit.lab.d,
      'Undid skip on frame 16',
    ]);
    // From another frame, it's that frame's own undo; back where the skip left the cursor, it's the skip again.
    await press('KeyX');
    await press('ArrowRight');
    await press('Ctrl+KeyZ');
    expect([frame(15).edit.state, s().status]).toEqual(['skipped', 'Nothing to undo on frame 18']);
    await press('ArrowLeft');
    await press('Ctrl+KeyZ');
    expect([s().active, frame(15).edit.state, s().status]).toEqual([15, 'corrected', 'Undid skip on frame 16']);
  });

  it('a run of one control’s steps undoes as one: a key held, or pressed again within a second', async () => {
    await openCineStill('detail');
    const held = (code: string, key: string) =>
      onKeyDown(new KeyboardEvent('keydown', { key, code, repeat: true, bubbles: true, cancelable: true }));
    // W pressed, held (its repeats), and S in the same run: D 2 → 5 → 4.
    await press('KeyW');
    held('KeyW', 'w');
    held('KeyW', 'w');
    await settle();
    await press('KeyS');
    expect(frame().edit.lab.d).toBe(4);
    await press('Ctrl+KeyZ');
    expect(frame().edit.lab.d).toBe(2);
    await press('Ctrl+Shift+KeyZ');
    expect(frame().edit.lab.d).toBe(4);
    // Another control's step ends the run; and a press over a second after the last is a run of its own.
    await press('KeyU');
    await press('KeyW');
    const now = Date.now();
    vi.spyOn(Date, 'now').mockReturnValue(now + 1500);
    await press('KeyW');
    vi.restoreAllMocks();
    expect(frame().edit.lab).toMatchObject({ d: 6, c: 1 });
    await press('Ctrl+KeyZ');
    expect(frame().edit.lab).toMatchObject({ d: 5, c: 1 });
    await press('Ctrl+KeyZ');
    expect(frame().edit.lab).toMatchObject({ d: 4, c: 1 });
  });

  it('each frame has its own history (FR-LAB-11)', async () => {
    await openCineStill('detail');
    await press('KeyW'); // frame 16
    await press('ArrowRight');
    await press('KeyS'); // frame 17
    await press('ArrowLeft');
    await press('Ctrl+KeyZ');
    expect([frame(15).edit.lab.d, frame(16).edit.lab.d]).toEqual([2, -1]);
  });

  it('in Review, Ctrl Z takes back a strip accept and goes back to where it was made', async () => {
    await openCineStill();
    await press('Shift+Enter');
    expect(s().active).toBe(18);
    await press('Ctrl+KeyZ');
    expect(states().slice(12, 18)).toEqual(['accepted', 'accepted', 'accepted', 'corrected', 'auto', 'auto']);
    expect([s().active, s().status]).toEqual([15, 'Undid accept on frames 16–18']);
    await press('Ctrl+Shift+KeyZ');
    expect(states().slice(12, 18)).toEqual(Array(6).fill('accepted'));
    // An accept in Review stays on its frame, and Ctrl Z there takes it back.
    s().go(19);
    await press('Space');
    await press('Ctrl+KeyZ');
    expect([frame(19).edit.state, s().status]).toEqual(['auto', 'Undid accept on frame 20']);
  });

  it('a strip accept in Review undoes in Edit as one change, from any frame it changed', async () => {
    await openCineStill();
    await press('Shift+Enter');
    await press('KeyZ');
    s().go(16); // frame 17: it was at auto
    await press('Ctrl+KeyZ');
    expect(states().slice(12, 18)).toEqual(['accepted', 'accepted', 'accepted', 'corrected', 'auto', 'auto']);
  });
});

describe('the Numpad preset (§7.3)', () => {
  const numpad = () => s().setPreference('keyPreset', { type: 'set', value: 'numpad' });

  it('corrects on the keypad, and Num Enter accepts', async () => {
    await numpad();
    await openCineStill('detail');
    const keys = [
      'Numpad7',
      'Numpad8',
      'Numpad8',
      'Numpad6',
      'NumpadAdd',
      'NumpadSubtract',
      'NumpadMultiply',
      'NumpadDecimal',
    ];
    for (const k of keys) await press(k);
    // From D+2 M−1: D+1, C+2, M−1, Y+1−1, K+1, S+1.
    expect(frame().edit.lab).toEqual({ d: 3, c: 2, m: -2, y: 0, k: 1, s: 1 });
    await press('Shift+NumpadDivide');
    expect(frame().edit.lab.k).toBe(-3);
    await press('Numpad0');
    expect(frame().edit.lab.s).toBe(0);
    // The letters are free again; the keys outside the block are as in Letters.
    await press('KeyW');
    expect(frame().edit.lab.d).toBe(3);
    await press('Backspace');
    expect(frame().edit).toMatchObject({ state: 'auto', lab: { d: 0, c: 0, m: 0, y: 0, k: 0, s: 0 } });
    await press('NumpadEnter');
    expect([frame(15).edit.state, s().active]).toEqual(['accepted', 16]);
    await press('KeyX');
    expect([frame(16).edit.state, s().active]).toEqual(['skipped', 17]);
  });

  it('in Review the keypad block points to Edit, as the letters do', async () => {
    await numpad();
    await openCineStill();
    await press('Numpad8');
    expect(s().status).toBe('Review — press Z to edit frame 16');
  });
});

describe('preferences from the palette', () => {
  const run = async (query: string) => {
    s().openPalette();
    s().setPaletteQuery(query);
    runCommand('palette.run');
    await settle();
  };

  it('switch the key preset and turn +D round, in the sheet’s words, and say so with the way back', async () => {
    await run('numpad keys');
    expect(d().preferences?.keys).toBe('numpad');
    expect(s().status).toMatch(/^Numpad keys: Num 7 is \+D · Letters again in Preferences /);
    await run('letters keys');
    expect(d().preferences?.keys).toBe('letters');
    s().openPalette();
    s().setPaletteQuery('+D makes');
    expect(visiblePalette(s())[0].label).toBe('+D makes the picture lighter');
    await run('+D makes');
    expect(d().preferences?.steps.invertDensity).toBe(true);
    expect(s().status).toMatch(/^\+D now makes the picture lighter; frames keep their look · darker again in /);
    s().openPalette();
    s().setPaletteQuery('+D makes');
    expect(visiblePalette(s())[0].label).toBe('+D makes the picture darker');
  });
});

describe('sign conventions (FR-LAB-05)', () => {
  it('turned round, +D lightens: the step is stored in print density and read the user’s way', async () => {
    await openCineStill('detail');
    expect(frame().steps.d).toBe(2);
    await s().setPreference('invertDensity', { type: 'set', value: true });
    expect(frame()).toMatchObject({ edit: { lab: { d: 2 } }, steps: { d: -2 } });
    await press('KeyW'); // +D
    expect(frame()).toMatchObject({ edit: { lab: { d: 1 } }, steps: { d: -1 } });
    await press('KeyU'); // +C: colour has its own toggle
    expect(frame().steps.c).toBe(frame().edit.lab.c);
  });
});

describe('offline rolls', () => {
  it("can't be opened until their drive is found; Locate finds it", async () => {
    await s().openScan('tx', 0);
    expect(s().screen).toBe('library');
    expect(s().status).toBe('Roll is offline — locate the drive to review');
    // The mock's first place holds another scan; the next is the drive, renamed.
    await s().locate('tx');
    expect(s().overlay).toBe('relinkError');
    await s().locateAgain();
    expect(s().overlay).toBe('relinkNotice');
    await s().openScan('tx', 0);
    expect(s().screen).toBe('scan');
  });

  it('keep their metadata editable (FR-LIB-11)', async () => {
    s().setRoll('tx', { notes: 'Archive box 3' });
    await settle();
    expect(d().rolls.tx.notes).toBe('Archive box 3');
  });
});

describe('Library', () => {
  it('j k move by roll, G to the last, gg to the first', async () => {
    await press('KeyJ');
    await press('KeyJ');
    expect(s().libSel).toBe(2);
    await press('Shift+KeyG');
    expect(s().libSel).toBe(5);
    pressKey('g', 'KeyG');
    pressKey('g', 'KeyG');
    expect(s().libSel).toBe(0);
  });

  it('[ and ] go to the month before and after, by its first roll, which goes to the top (FR-LIB-14)', async () => {
    const jumps = s().libJumps;
    await press('BracketRight');
    await press('BracketRight');
    expect(s().libSel).toBe(2);
    await press('BracketRight');
    expect(s().libSel).toBe(4);
    s().setLibSel(3);
    await press('BracketLeft');
    expect(s().libSel).toBe(2);
    await press('BracketLeft');
    expect(s().libSel).toBe(1);
    expect(s().libJumps).toBe(jumps + 5);
  });

  it('↵ opens the roll page, o opens scanning where it was left, Space the sleeve', async () => {
    await press('Enter');
    expect([s().screen, s().rollId]).toEqual(['roll', 'cs']);
    s().goLibrary();
    await press('KeyO');
    expect([s().screen, s().active]).toEqual(['scan', 15]);
    s().goLibrary();
    await press('Space');
    expect(s().sleeveOpen).toBe('cs');
  });

  it('in the sleeve, arrows page through rolls, ↵ opens the roll page and o scanning, as in the library', async () => {
    await press('Space');
    await press('ArrowRight');
    expect(s().sleeveOpen).toBe('pt');
    await press('Enter');
    expect([s().screen, s().rollId]).toEqual(['roll', 'pt']);
    await press('Escape');
    await press('Space');
    await press('KeyO');
    expect([s().screen, s().rollId]).toEqual(['scan', 'pt']);
  });

  it('V toggles strips and sleeves', async () => {
    await press('KeyV');
    expect(s().libView).toBe('sleeve');
  });

  it('⇧⌫ asks to remove the selected roll over the library; ⇧L locates the selected roll if it is offline', async () => {
    await press('KeyJ');
    await press('Shift+Backspace');
    expect([s().screen, s().overlay, s().removing]).toEqual(['library', 'remove', 'pt']);
    await press('Escape');
    expect([s().screen, s().overlay, s().removing]).toEqual(['library', null, null]);
    await press('Shift+Backspace');
    await press('Enter');
    expect([s().screen, d().rolls.pt]).toEqual(['library', undefined]);
    // CineStill's folder is there: nothing to locate.
    s().setLibSel(0);
    await press('Shift+KeyL');
    expect(s().overlay).toBeNull();
    s().setLibSel(d().view!.rolls.indexOf('tx'));
    await press('Shift+KeyL');
    expect(s().relink?.roll).toBe('tx');
  });

  it('the list is the backend’s answer to the query', async () => {
    s().setFilter({ process: 'bw' });
    await settle();
    expect(d().view!.rolls).toEqual(['hp2', 'hp', 'tx']);
    s().setSearch('harbour');
    await settle();
    expect(d().view!.rolls).toEqual(['hp2']);
    s().clearFilters();
    await settle();
    expect(d().view!.rolls).toHaveLength(6);
  });
});

describe('Esc and history', () => {
  it('closes an overlay first, then returns to the page you came from', async () => {
    await press('Enter'); // library → roll page
    await press('Enter'); // roll page → scanning
    expect(s().screen).toBe('scan');
    onKeyDown(new KeyboardEvent('keydown', { key: '?', code: 'Slash', shiftKey: true }));
    expect(s().overlay).toBe('keys');
    await press('Escape');
    expect([s().overlay, s().screen]).toEqual([null, 'scan']);
    await press('Escape');
    expect(s().screen).toBe('roll');
    await press('Escape');
    expect(s().screen).toBe('library');
  });

  it('after an import, Esc goes back to where it was started, never to the import (#371)', async () => {
    vi.useFakeTimers();
    const importAll = async () => {
      await press('Enter'); // choose folder
      await press('Enter'); // a repeat roll: the import starts from the folder step (FR-IMP-11)
      await vi.advanceTimersByTimeAsync(READ_MS * 40);
      await press('Enter'); // open it
    };
    // From the library: a new roll, opened in Review.
    await press('Ctrl+KeyI');
    await importAll();
    expect(s().screen).toBe('scan');
    await press('Escape');
    expect(s().screen).toBe('library');
    await press('Escape');
    expect(s().screen).toBe('library');
    // From a roll page: a new scan of it, back on its roll page.
    s().openRoll('pt');
    await settle();
    await press('Ctrl+KeyI');
    expect([s().screen, s().imp.mode]).toEqual(['import', 'existing']);
    await importAll();
    expect([s().screen, s().rollId]).toEqual(['roll', 'pt']);
    await press('Escape');
    expect(s().screen).toBe('library');
    // Left with Ctrl [: Esc doesn't open it again.
    await press('Ctrl+KeyI');
    await press('Ctrl+BracketLeft');
    expect(s().screen).toBe('library');
    await press('Escape');
    expect(s().screen).toBe('library');
  });

  it('Ctrl [ steps up a level; Ctrl L goes to the library', async () => {
    await openCineStill('detail');
    await press('Ctrl+BracketLeft');
    expect(s().screen).toBe('scan');
    await press('Ctrl+BracketLeft');
    expect(s().screen).toBe('roll');
    await press('Ctrl+KeyL');
    expect(s().screen).toBe('library');
  });
});

describe('Roll page', () => {
  const openPortra = () => s().openRoll('pt');

  it('P sets the selected variant as the pick', async () => {
    openPortra();
    await press('KeyJ');
    await press('KeyP');
    expect(curRoll(s())!.pick).toEqual({ scan: 'pt-2', variant: 'v-warm' });
    expect(s().status).toBe('Scan 2 · warm is now the pick');
  });

  it('⌫ asks, ↵ deletes the variant and moves the pick, Ctrl Z restores both', async () => {
    openPortra();
    await press('Backspace');
    expect(s().overlay).toBe('delVar');
    await press('Enter');
    expect(variants('pt', 'pt-2')).toEqual(['warm']);
    expect(d().rolls.pt.pick).toEqual({ scan: 'pt-2', variant: 'v-warm' });
    expect(s().status).toBe('Deleted “neutral” · Ctrl Z to undo');
    await press('Ctrl+KeyZ');
    expect(variants('pt', 'pt-2')).toEqual(['neutral', 'warm']);
    expect(d().rolls.pt.pick).toEqual({ scan: 'pt-2', variant: 'default' });
  });

  it('Ctrl Z is the library’s on its pages only: not in the import, a dialog or a mode (§7.4, #358)', async () => {
    openPortra();
    await press('Backspace');
    await press('Enter');
    expect(variants('pt', 'pt-2')).toEqual(['warm']);
    await press('Ctrl+KeyI');
    expect(s().screen).toBe('import');
    await press('Ctrl+KeyZ');
    expect(variants('pt', 'pt-2')).toEqual(['warm']);
    await press('Escape');
    expect(s().screen).toBe('roll');
    s().openOverlay('prefs');
    await press('Ctrl+KeyZ');
    expect(variants('pt', 'pt-2')).toEqual(['warm']);
    await press('Escape');
    // A mode with nothing to undo keeps its key: it reaches nothing else.
    await openCineStill('detail');
    await press('Shift+KeyC');
    expect(s().mode?.kind).toBe('corners');
    await press('Ctrl+KeyZ');
    expect(variants('pt', 'pt-2')).toEqual(['warm']);
    await press('Escape');
    s().goLibrary();
    await press('Ctrl+KeyZ');
    expect(variants('pt', 'pt-2')).toEqual(['neutral', 'warm']);
  });

  it("a scan's last variant can't be deleted", async () => {
    openPortra();
    await press('KeyJ');
    await press('KeyJ'); // Scan 1 · default
    await press('Backspace');
    expect(s().overlay).toBe(null);
    expect(s().status).toBe('Scan 1 has one variant — a scan needs at least one');
  });

  it('Ctrl ⇧D duplicates the selected variant (FR-VER-02)', async () => {
    openPortra();
    await press('KeyJ'); // warm: 12 accepted
    await press('Ctrl+Shift+KeyD');
    const v = d().rolls.pt.scans.find((x) => x.id === 'pt-2')!.summary!.variants[2];
    expect(v.name).toBe('warm copy');
    expect(v.states.filter((st) => st === 'accepted')).toHaveLength(12);
    expect(s().rowSel).toEqual({ scan: 'pt-2', variant: v.id });
    expect(s().status).toBe('Duplicated “warm” as “warm copy”');
  });

  it('a new variant from auto starts with every frame at auto', async () => {
    openPortra();
    await s().newVariant('auto');
    const v = d().rolls.pt.scans.find((x) => x.id === 'pt-2')!.summary!.variants[2];
    expect(v.states.every((st) => st === 'auto')).toBe(true);
  });

  it('↵ opens the selected variant, with its own frames', async () => {
    openPortra();
    await press('KeyJ');
    await press('Enter');
    expect(s().view).toEqual({ scan: 'pt-2', variant: 'v-warm' });
    expect(s().active).toBe(12); // warm: first 12 accepted
  });

  it('metadata edits reach the library and the scan folder', async () => {
    openPortra();
    s().setRoll('pt', { camera: 'Nikon F3' });
    await settle();
    expect(d().rolls.pt.camera).toBe('Nikon F3');
  });
});

describe('Import', () => {
  it('U and ⌫ reach the steps, j k choose, ↵ goes on, and the new roll opens', async () => {
    vi.useFakeTimers();
    await press('Ctrl+KeyI');
    expect(s().screen).toBe('import');
    await press('Enter'); // choose folder
    expect(d().importFolder.listing?.files).toHaveLength(37);
    // A repeat roll starts from the folder step; U is its setup's step, the others behind it (FR-IMP-11).
    await press('KeyU');
    await press('Backspace');
    await press('Backspace'); // → Roll
    expect(s().imp.step).toBe('roll');
    await press('KeyJ');
    expect(s().imp.mode).toBe('existing');
    await press('KeyK');
    await press('Enter'); // → Metadata
    await press('Backspace');
    expect(s().imp.step).toBe('roll');
    await press('Enter');
    await press('Enter'); // → Scan setup
    await press('KeyK');
    expect(d().importView?.chosen.flat).toBe('none');
    await press('Enter'); // start import
    expect(importProgress(s().imp, d().imports)).toMatchObject({ done: 0, total: 37, finished: false });
    await press('Enter'); // nothing yet: still importing
    expect(s().screen).toBe('import');
    await vi.advanceTimersByTimeAsync(READ_MS * 40);
    expect(importProgress(s().imp, d().imports)).toMatchObject({ done: 37, total: 37, finished: true });
    await press('Enter');
    expect(s().screen).toBe('scan');
    const roll = curRoll(s())!;
    // Nothing made up (FR-LIB-06): no stock, no dates, no camera or lens.
    expect(roll.name).toBe('Roll');
    expect([roll.stock, roll.camera, roll.lens, roll.shot.start]).toEqual([null, '', '', undefined]);
    // No flat-field: DSC_0001 is a frame.
    expect(d().open!.frameIds).toHaveLength(37);
    expect(d().order[0]).toBe(roll.id);
  });

  it('dates the scan by its files’ first capture (FR-LIB-05)', async () => {
    vi.useFakeTimers();
    await press('Ctrl+KeyI');
    await press('Enter'); // the sample folder, captured from 22 Sep 2026 14:02
    expect(s().imp.scanDate).toBe('22 Sep 2026');
    for (let i = 0; i < 4; i++) await press('Enter'); // through to the import
    await vi.advanceTimersByTimeAsync(READ_MS * 40);
    const scan = d().rolls[d().order[0]].scans[0];
    expect(scan.summary?.scanDate).toBe('2026-09-22');
  });

  /** From the library to the scan setup step of the sample folder. */
  async function toSetup() {
    await press('Ctrl+KeyI');
    await press('Enter'); // choose folder
    await press('KeyU'); // a repeat roll's setup (FR-IMP-11)
    expect(s().imp.step).toBe('setup');
  }

  const FOLDER = '/Users/eva/Scans/2026-09-22 ektar';

  it('suggests the folder’s flat-field on the last used setup, and saves them as a setup', async () => {
    vi.useFakeTimers();
    await toSetup();
    expect(d().importView?.setup).toBe('Copy stand · LED panel · 60mm macro 1:1');
    expect(d().importView?.suggested).toEqual({ path: `${FOLDER}/DSC_0001.NEF`, from: 'folder' });
    await press('Enter'); // start import
    await vi.advanceTimersByTimeAsync(READ_MS * 40);
    await press('Enter');
    // The flat-field is not a frame.
    expect(d().open!.frameIds).toHaveLength(36);
    // A new flat for the last used setup: its flat from now on.
    expect(d().setups[0]).toMatchObject({
      name: 'Copy stand · LED panel · 60mm macro 1:1',
      flatField: `${FOLDER}/DSC_0001.NEF`,
    });
    expect(d().open!.scan.scanSetupId).toBe(d().setups[0].id);
  });

  it('↵ on “Choose another file…” picks one, and the import uses it', async () => {
    vi.useFakeTimers();
    await toSetup();
    await press('KeyJ');
    expect(d().importView?.chosen.flat).toBe('file');
    await press('Enter'); // no file yet: the picker
    expect(s().imp.step).toBe('setup');
    expect(d().importView?.chosen.flatFile).toBe('/Users/eva/Scans/flats/flat_2026-10-02.NEF');
    await press('Enter'); // start import
    await vi.advanceTimersByTimeAsync(READ_MS * 40);
    await press('Enter');
    // The folder's own candidate stays a frame.
    expect(d().open!.frameIds).toHaveLength(37);
    expect(d().setups[0].flatField).toBe('/Users/eva/Scans/flats/flat_2026-10-02.NEF');
  });

  it('a step’s keys do nothing on the others, where no scope binds them, so the browser has them (#677)', async () => {
    vi.useFakeTimers();
    const picker = vi.spyOn(backend().platform, 'chooseFolder');
    /** Whether a command took the key, and whether a scope in play, the outer ones included, binds it. */
    const pressed = (key: string, code: string) => {
      const e = new KeyboardEvent('keydown', { key, code, cancelable: true });
      onKeyDown(e);
      return { taken: e.defaultPrevented, bound: !!resolve([chordFromEvent(e)!], activeScopes(null, s())) };
    };
    const loose = { taken: false, bound: false };
    await press('Ctrl+KeyI');
    // The folder step's ←, with no folder to its left: its scope keeps it, and it does nothing.
    expect(pressed('ArrowLeft', 'ArrowLeft')).toEqual({ taken: false, bound: true });
    expect([pressed('s', 'KeyS'), pressed('u', 'KeyU')]).toEqual([loose, loose]);
    await press('Enter'); // the sample folder, a repeat roll's
    picker.mockClear();
    const folder = d().importFolder.listing?.path;
    const mirrored = d().importView?.mirrored;
    await press('KeyU'); // its setup step
    const folderKeys = [
      ['f', 'KeyF'],
      ['ArrowLeft', 'ArrowLeft'],
      ['ArrowRight', 'ArrowRight'],
      ['h', 'KeyH'],
      ['l', 'KeyL'],
    ];
    for (const step of ['setup', 'metadata', 'roll'] as const) {
      expect(s().imp.step).toBe(step);
      const off = [...folderKeys, ['u', 'KeyU'], ...(step === 'setup' ? [] : [['s', 'KeyS']])];
      for (const [key, code] of off) expect(pressed(key, code), `${key} on the ${step} step`).toEqual(loose);
      await press('Backspace');
    }
    await settle();
    expect(picker).not.toHaveBeenCalled();
    expect([d().importFolder.listing?.path, d().importView?.mirrored]).toEqual([folder, mirrored]);
  });

  it('a folder dropped on the window starts an import of it', async () => {
    window.dispatchEvent(new Event('drop'));
    await settle();
    await settle();
    expect(s().screen).toBe('import');
    expect(d().importFolder.listing?.path).toBe(FOLDER);
  });
});

describe('Export dialog', () => {
  it('↵ exports the accepted frames, A exports all', async () => {
    await openCineStill();
    await press('Ctrl+KeyE');
    expect(s().overlay).toBe('export');
    await press('Enter');
    expect(s().status).toBe('Exporting 14 frames → …/2026-09 cinestill/export · keep working · Ctrl J shows progress');
    await press('Ctrl+KeyE');
    await press('KeyA');
    expect(s().status).toBe('Queued — waits its turn · 36 frames · Ctrl J shows the queue');
  });

  it('queues the export, which the mock writes frame by frame', async () => {
    vi.useFakeTimers();
    await openCineStill();
    await press('Ctrl+KeyE');
    await press('KeyA');
    expect(s().status).toBe('Exporting 36 frames → …/2026-09 cinestill/export · keep working · Ctrl J shows progress');
    expect(d().exports.map((j) => j.state.type)).toEqual(['running']);
    // A second export waits its turn.
    await press('Ctrl+KeyE');
    await press('Enter');
    expect(d().exports.map((j) => j.state)).toEqual([{ type: 'running' }, { type: 'waiting', place: 1 }]);
    await vi.advanceTimersByTimeAsync(EXPORT_MS * 60);
    const [second, first] = d().exports;
    expect([first.state.type, second.state.type]).toEqual(['done', 'done']);
    // The sample folder already had frames 1 and 2: kept both; frame 22: the disk is full.
    expect([first.total, first.written, first.keptBoth]).toEqual([36, 35, 2]);
    expect(first.failed).toEqual([
      { number: 22, name: 'dsc_0022.tif', reason: { type: 'notWritten', problem: 'diskFull' } },
    ]);
    vi.useRealTimers();
  });

  it('says why an export can’t start, and exports nothing', async () => {
    // v7's Harbour: its scan is on a read-only drive.
    s().openRoll('hp2');
    await press('Ctrl+KeyE');
    expect(s().overlay).toBe('export');
    expect(s().exportPlan?.blocked).toEqual({ type: 'notWritable', folder: '/Users/eva/Scans/2026-07 hp5 b/export' });
    await press('Enter');
    expect(s().overlay).toBe('export');
  });

  it('refuses to export an offline roll', async () => {
    s().openRoll('tx');
    await press('Ctrl+KeyE');
    expect(s().overlay).toBe(null);
    expect(s().status).toBe('Roll is offline — locate the drive to export');
  });
});

describe('dispatcher', () => {
  /** Dispatch on a real element so focus scopes apply; returns whether the key was taken. */
  function pressOn(target: HTMLElement, key: string, code: string, init: KeyboardEventInit = {}) {
    const e = new KeyboardEvent('keydown', { key, code, bubbles: true, cancelable: true, ...init });
    target.addEventListener('keydown', onKeyDown, { once: true });
    target.dispatchEvent(e);
    return e.defaultPrevented;
  }

  it('a sequence waits for its next key, and gives up after 500 ms', () => {
    vi.useFakeTimers();
    s().setLibSel(3);
    pressKey('g', 'KeyG');
    vi.advanceTimersByTime(600);
    pressKey('g', 'KeyG');
    expect(s().libSel).toBe(3);
    pressKey('g', 'KeyG');
    expect(s().libSel).toBe(0);
  });

  it('a broken sequence starts over from the new key', () => {
    s().setLibSel(3);
    pressKey('g', 'KeyG');
    pressKey('j', 'KeyJ');
    expect(s().libSel).toBe(4);
  });

  it('text fields keep their keys; Esc leaves the field', () => {
    const input = document.body.appendChild(document.createElement('input'));
    input.focus();
    expect(pressOn(input, 'j', 'KeyJ')).toBe(false);
    expect(s().libSel).toBe(0);
    expect(pressOn(input, 'Escape', 'Escape')).toBe(true);
    expect(document.activeElement).not.toBe(input);
    input.remove();
  });

  it('Esc on a button reached with Tab lets go of it first; then it goes back', async () => {
    s().openRoll('pt');
    const button = document.body.appendChild(document.createElement('button'));
    button.focus();
    expect(pressOn(button, 'Escape', 'Escape')).toBe(true);
    expect([document.activeElement, s().screen]).toEqual([document.body, 'roll']);
    await press('Escape');
    expect(s().screen).toBe('library');
    button.remove();
  });

  it('in a dialog or a mode, Esc on a focused button closes it or cancels it', async () => {
    s().openRoll('pt');
    s().openOverlay('keys');
    const button = document.body.appendChild(document.createElement('button'));
    button.focus();
    expect(pressOn(button, 'Escape', 'Escape')).toBe(true);
    expect([s().overlay, s().screen]).toEqual([null, 'roll']);
    await s().openScan('cs', 15);
    useApp.setState({ screen: 'detail' });
    runCommand('edit.crop');
    expect(s().mode?.kind).toBe('crop');
    button.focus();
    expect(pressOn(button, 'Escape', 'Escape')).toBe(true);
    expect(s().mode).toBeNull();
    button.remove();
  });

  describe('Esc, ↵ and Space in a dialog', () => {
    /** `el` inside an element standing for the dialog, as DialogShell's content is. */
    function inDialog<T extends HTMLElement>(el: T) {
      const dialog = document.body.appendChild(document.createElement('div'));
      dialog.dataset.dlg = '1';
      dialog.tabIndex = -1;
      dialog.appendChild(el);
      return { el, dialog };
    }
    const control = () => {
      const c = document.createElement('div');
      c.dataset.keyScope = 'controls';
      c.tabIndex = 0;
      return c;
    };

    afterEach(() => document.querySelectorAll('[data-dlg]').forEach((d) => d.remove()));

    it.each([
      ['a control', control],
      ['a text field', () => document.createElement('input')],
    ])('on %s lets go of it, focus staying in the dialog; a second Esc closes it', async (_, make) => {
      s().openRoll('pt');
      s().openOverlay('prefs');
      const { el, dialog } = inDialog(make());
      el.focus();
      expect(pressOn(el, 'Escape', 'Escape')).toBe(true);
      expect([document.activeElement, s().overlay]).toEqual([dialog, 'prefs']);
      expect(pressOn(dialog, 'Escape', 'Escape')).toBe(true);
      expect([s().overlay, s().screen]).toEqual([null, 'roll']);
    });

    it('lets go of a control in a dialog opened over a mode, whose keys are the dialog’s', async () => {
      await openCineStill('detail');
      runCommand('edit.crop');
      s().openOverlay('prefs');
      const { el, dialog } = inDialog(control());
      el.focus();
      expect(pressOn(el, 'Escape', 'Escape')).toBe(true);
      expect([document.activeElement, s().overlay, s().mode?.kind]).toEqual([dialog, 'prefs', 'crop']);
    });

    it.each([
      ['↵', 'Enter', {}],
      ['Space', 'Space', {}],
      ['⇧↵', 'Enter', { shiftKey: true }],
    ])('leaves %s to a choice in a dialog opened over a mode (#715)', async (_, code, init) => {
      await openCineStill('detail');
      runCommand('edit.crop');
      s().openOverlay('prefs');
      const { el } = inDialog(control());
      el.dataset.ctl = 'uiScale';
      el.focus();
      const before = d().preferenceValues.uiScale;
      expect(pressOn(el, KEYS[code], code, init)).toBe(true);
      await settle();
      expect([d().preferenceValues.uiScale === before, s().overlay, s().mode?.kind]).toEqual([false, 'prefs', 'crop']);
    });

    it('on a button among its controls closes it, as Cancel', () => {
      s().openRoll('pt');
      s().openOverlay('export');
      const button = document.createElement('button');
      button.dataset.keyScope = 'controls';
      inDialog(button);
      button.focus();
      expect(pressOn(button, 'Escape', 'Escape')).toBe(true);
      expect(s().overlay).toBeNull();
    });

    it('where the dialog put focus as it opened closes it; once focus has moved, it lets go', () => {
      s().openRoll('pt');
      s().openOverlay('prefs');
      const { el: first, dialog } = inDialog(control());
      const second = dialog.appendChild(control());
      giveFocus(first);
      expect(pressOn(first, 'Escape', 'Escape')).toBe(true);
      expect(s().overlay).toBeNull();
      s().openOverlay('prefs');
      giveFocus(first);
      second.focus();
      first.focus();
      expect(pressOn(first, 'Escape', 'Escape')).toBe(true);
      expect([document.activeElement, s().overlay]).toEqual([dialog, 'prefs']);
    });

    it('in the command palette’s field closes the palette: the field is the palette', () => {
      s().openPalette();
      const { el: input, dialog } = inDialog(document.createElement('input'));
      dialog.dataset.keyScope = 'palette';
      input.focus();
      expect(pressOn(input, 'Escape', 'Escape')).toBe(true);
      expect(s().palette.open).toBe(false);
    });
  });

  // WebKit ends the composition before the keydown of the ↵ that confirms it: only keyCode 229 says so.
  it.each([{ isComposing: true }, { keyCode: 229 }])('an input method keeps its keys (%o)', (composing) => {
    s().openRoll('pt');
    s().startRename();
    const input = document.body.appendChild(document.createElement('input'));
    input.dataset.keyScope = 'rename';
    input.focus();
    expect(pressOn(input, 'Enter', 'Enter', composing)).toBe(false);
    expect(s().renaming).not.toBe(null);
    expect(pressOn(input, 'Escape', 'Escape', composing)).toBe(false);
    expect([s().renaming === null, document.activeElement]).toEqual([false, input]);
    input.remove();
  });

  it('a focused region adds its scope: ↓ in the palette moves the highlight, not the library', () => {
    s().openPalette();
    const region = document.body.appendChild(document.createElement('div'));
    region.dataset.keyScope = 'palette';
    const input = region.appendChild(document.createElement('input'));
    expect(pressOn(input, 'ArrowDown', 'ArrowDown')).toBe(true);
    expect(s().palette.hi).toBe(1);
    expect(s().libSel).toBe(0);
    expect(pressOn(input, 'Escape', 'Escape')).toBe(true);
    expect(s().palette.open).toBe(false);
    region.remove();
  });

  it('an inner scope shadows an outer one: Esc closes the dialog before going back', async () => {
    s().openRoll('pt');
    s().openOverlay('keys');
    await press('Escape');
    expect([s().overlay, s().screen]).toEqual([null, 'roll']);
  });

  it('a disabled command lets the key through untouched', () => {
    s().goImport();
    expect(s().imp.step).toBe('folder');
    const e = new KeyboardEvent('keydown', { key: 'Backspace', code: 'Backspace', cancelable: true });
    onKeyDown(e);
    expect(e.defaultPrevented).toBe(false);
  });

  it('keys a command passes on keep their default: Tab moves focus', () => {
    const e = new KeyboardEvent('keydown', { key: 'Tab', code: 'Tab', cancelable: true });
    onKeyDown(e);
    expect(e.defaultPrevented).toBe(false);
  });

  it('losing window focus releases held keys', async () => {
    await openCineStill();
    onKeyDown(new KeyboardEvent('keydown', { key: '\\', code: 'Backslash' }));
    expect(s().before).toBe(true);
    onBlur();
    expect(s().before).toBe(false);
  });
});
