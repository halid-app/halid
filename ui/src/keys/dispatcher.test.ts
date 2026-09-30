// Keyboard behaviour, as specified in the handoff README ("Interactions and
// behaviour"), driven through the real key map, dispatcher and store.
import { afterEach, describe, expect, it, vi } from 'vitest';
import { curFrames, curRoll, useApp } from '../store/app';
import { onBlur, onKeyDown, onKeyUp } from './dispatcher';

const KEYS: Record<string, string> = {
  Enter: 'Enter',
  Space: ' ',
  Escape: 'Escape',
  Backspace: 'Backspace',
  Equal: '=',
  BracketLeft: '[',
  ArrowUp: 'ArrowUp',
  ArrowDown: 'ArrowDown',
  ArrowLeft: 'ArrowLeft',
  ArrowRight: 'ArrowRight',
  Backslash: '\\',
};

/** Press a key by physical code, e.g. "KeyQ", "Shift+Enter", "Ctrl+KeyZ". */
function press(combo: string) {
  const parts = combo.split('+');
  const code = parts.pop()!;
  const shift = parts.includes('Shift');
  const ctrl = parts.includes('Ctrl');
  const letter = /^Key([A-Z])$/.exec(code)?.[1];
  const digit = /^Digit(\d)$/.exec(code)?.[1];
  const key = letter ? (shift ? letter : letter.toLowerCase()) : (digit ?? KEYS[code] ?? code);
  const init = { key, code, shiftKey: shift, ctrlKey: ctrl, bubbles: true, cancelable: true };
  onKeyDown(new KeyboardEvent('keydown', init));
  onKeyUp(new KeyboardEvent('keyup', init));
}
const pressKey = (key: string, code: string) => onKeyDown(new KeyboardEvent('keydown', { key, code }));

const s = () => useApp.getState();
const frame = (i = s().active) => curFrames(s())[i];

/** Open CineStill frame 16 (index 15, CORRECTED D+2 M−1), in Review or Edit. */
function openCineStill(screen: 'scan' | 'detail' = 'scan') {
  s().openScan('cs', 15);
  useApp.setState({ screen });
}

afterEach(() => {
  vi.useRealTimers();
  onBlur(); // no held keys or half-typed sequences carry over
});

describe('Review', () => {
  it('correction keys never edit in Review: they point to Edit', () => {
    openCineStill();
    press('KeyQ');
    expect(frame().steps.d).toBe(2);
    expect(s().toastMsg).toBe('Review — press Z to edit frame 16');
  });

  it('Enter accepts the frame in place', () => {
    openCineStill();
    press('Enter');
    expect(frame().state).toBe('ACCEPTED');
    expect(s().active).toBe(15);
  });

  it('Space toggles accepted in place', () => {
    openCineStill();
    press('Space');
    expect(frame().state).toBe('ACCEPTED');
    expect(s().active).toBe(15);
    press('Space');
    expect(frame().state).toBe('CORRECTED');
  });

  it('X skips in place; X again unskips', () => {
    openCineStill();
    press('KeyX');
    expect(frame(15).state).toBe('SKIPPED');
    expect(s().active).toBe(15);
    press('KeyX');
    expect(frame(15).state).toBe('CORRECTED');
  });

  it('Enter accepts a skipped frame', () => {
    openCineStill();
    press('KeyX');
    press('Enter');
    expect(frame(15).state).toBe('ACCEPTED');
  });

  it('⇧↵ accepts the strip and jumps to the next one', () => {
    openCineStill();
    press('Shift+Enter');
    expect(
      curFrames(s())
        .slice(12, 18)
        .map((f) => f.state),
    ).toEqual(Array(6).fill('ACCEPTED'));
    expect(s().active).toBe(18);
  });

  it("Ctrl ⇧↵ applies the frame's steps to the remaining frames", () => {
    openCineStill();
    press('Ctrl+Shift+Enter');
    expect(
      curFrames(s())
        .slice(16)
        .every((f) => f.steps.d === 2 && f.steps.m === -1),
    ).toBe(true);
    expect(s().toastMsg).toBe("Applied frame 16's steps to 20 frames");
  });

  it('= copies the previous frame, ⌫ resets to auto', () => {
    openCineStill();
    s().go(16);
    press('Equal');
    expect(frame().steps).toMatchObject({ d: 2, m: -1 });
    press('Backspace');
    expect(frame()).toMatchObject({ state: 'AUTO', steps: { d: 0, m: 0 } });
  });

  it('↑↓ and j k move by strip; h l by frame; Home/End', () => {
    openCineStill();
    press('KeyJ');
    expect(s().active).toBe(21);
    press('ArrowUp');
    expect(s().active).toBe(15);
    press('KeyH');
    expect(s().active).toBe(14);
    press('End');
    expect(s().active).toBe(35);
    press('Home');
    expect(s().active).toBe(0);
  });

  it('V cycles overview → strip → single, and paging follows the layout', () => {
    openCineStill();
    press('KeyV');
    expect(s().reviewMode).toBe('strip');
    press('KeyJ'); // 3 frames per page on 35mm
    expect(s().active).toBe(18);
    press('KeyV');
    press('KeyJ');
    expect(s().reviewMode).toBe('single');
    expect(s().active).toBe(19);
    press('KeyV');
    expect(s().reviewMode).toBe('grid');
  });

  it('B cycles the surround of the current view only', () => {
    openCineStill();
    press('KeyB');
    expect([s().surroundReview, s().surroundEdit]).toEqual(['dark', 'black']);
    press('KeyZ');
    press('KeyB');
    press('KeyB');
    expect([s().surroundReview, s().surroundEdit]).toEqual(['dark', 'mid']);
  });

  it('holding \\ shows the before image until the key is released', () => {
    openCineStill();
    onKeyDown(new KeyboardEvent('keydown', { key: '\\', code: 'Backslash' }));
    expect(s().before).toBe(true);
    onKeyUp(new KeyboardEvent('keyup', { key: '\\', code: 'Backslash' }));
    expect(s().before).toBe(false);
  });
});

describe('Edit', () => {
  it('Q/A W/S E/D R/F T/G step by position; Shift ×4; +D is darker', () => {
    openCineStill('detail');
    press('KeyQ');
    press('Shift+KeyW');
    press('KeyD');
    press('KeyT');
    expect(frame().steps).toEqual({ d: 3, c: 4, m: -2, y: 0, k: 1 });
    expect(frame().state).toBe('CORRECTED');
  });

  it('C/M/Y are inactive on B&W rolls', () => {
    s().openScan('hp', 4);
    useApp.setState({ screen: 'detail' });
    press('KeyW');
    expect(frame().steps.c).toBe(0);
    expect(s().toastMsg).toBe('C is inactive on B&W rolls');
  });

  it('1–9 switch the Edit tabs', () => {
    openCineStill('detail');
    press('Digit5');
    expect(s().detailTab).toBe('Tone');
  });

  it('Ctrl Z undoes corrections and states', () => {
    openCineStill('detail');
    press('KeyQ');
    press('Enter');
    press('Ctrl+KeyZ');
    press('Ctrl+KeyZ');
    expect(curFrames(s())[15]).toMatchObject({ state: 'CORRECTED', steps: { d: 2 } });
  });

  it("offline rolls can't be edited", () => {
    s().openScan('tx', 0);
    useApp.setState({ screen: 'detail' });
    const before = frame().steps.d;
    press('KeyQ');
    expect(frame().steps.d).toBe(before);
    expect(s().toastMsg).toBe('Roll is offline — locate the drive to edit');
  });
});

describe('Library', () => {
  it('j k move by roll, G to the last, gg to the first', () => {
    press('KeyJ');
    press('KeyJ');
    expect(s().libSel).toBe(2);
    press('Shift+KeyG');
    expect(s().libSel).toBe(4);
    pressKey('g', 'KeyG');
    pressKey('g', 'KeyG');
    expect(s().libSel).toBe(0);
  });

  it('↵ opens the roll page, o opens scanning at the first open frame, Space the sleeve', () => {
    press('Enter');
    expect([s().screen, s().rollId]).toEqual(['roll', 'cs']);
    s().goLibrary();
    press('KeyO');
    expect([s().screen, s().active]).toEqual(['scan', 15]);
    s().goLibrary();
    press('Space');
    expect(s().sleeveOpen).toBe('cs');
  });

  it('in the sleeve, arrows page through rolls and ↵ opens scanning', () => {
    press('Space');
    press('ArrowRight');
    expect(s().sleeveOpen).toBe('pt');
    press('Enter');
    expect([s().screen, s().rollId]).toEqual(['scan', 'pt']);
  });

  it('V toggles strips and sleeves', () => {
    press('KeyV');
    expect(s().libView).toBe('sleeve');
  });
});

describe('Esc and history', () => {
  it('closes an overlay first, then returns to the page you came from', () => {
    press('Enter'); // library → roll page
    press('Enter'); // roll page → scanning
    expect(s().screen).toBe('scan');
    onKeyDown(new KeyboardEvent('keydown', { key: '?', code: 'Slash', shiftKey: true }));
    expect(s().overlay).toBe('keys');
    press('Escape');
    expect([s().overlay, s().screen]).toEqual([null, 'scan']);
    press('Escape');
    expect(s().screen).toBe('roll');
    press('Escape');
    expect(s().screen).toBe('library');
  });

  it('Ctrl [ steps up a level; Ctrl L goes to the library', () => {
    openCineStill('detail');
    press('Ctrl+BracketLeft');
    expect(s().screen).toBe('scan');
    press('Ctrl+BracketLeft');
    expect(s().screen).toBe('roll');
    press('Ctrl+KeyL');
    expect(s().screen).toBe('library');
  });
});

describe('Roll page', () => {
  const openPortra = () => s().openRoll('pt');

  it('P sets the selected variant as the pick', () => {
    openPortra();
    press('KeyJ');
    press('KeyP');
    expect(curRoll(s()).pick).toEqual({ s: 0, v: 1 });
    expect(s().toastMsg).toBe('Scan 2 · warm is now the pick');
  });

  it('⌫ asks, ↵ deletes the variant and moves the pick, Ctrl Z restores it', () => {
    openPortra();
    press('Backspace');
    expect(s().overlay).toBe('delVar');
    press('Enter');
    const r = curRoll(s());
    expect(r.scans[0].variants.map((v) => v.name)).toEqual(['warm']);
    expect(r.pick).toEqual({ s: 0, v: 0 });
    press('Ctrl+KeyZ');
    expect(curRoll(s()).scans[0].variants.map((v) => v.name)).toEqual(['neutral', 'warm']);
  });

  it("a scan's last variant can't be deleted", () => {
    openPortra();
    press('KeyJ');
    press('KeyJ'); // Scan 1 · default
    press('Backspace');
    expect(s().overlay).toBe(null);
    expect(s().toastMsg).toBe('Scan 1 has one variant — a scan needs at least one');
  });

  it('Ctrl D adds a variant that starts from auto', () => {
    openPortra();
    press('Ctrl+KeyD');
    const v = curRoll(s()).scans[0].variants[2];
    expect(v.name).toBe('variant 3');
    expect(v.frames.every((f) => f.state === 'AUTO')).toBe(true);
    expect(s().rowSel).toEqual({ s: 0, v: 2 });
  });

  it('↵ opens the selected variant, with its own frames', () => {
    openPortra();
    press('KeyJ');
    press('Enter');
    expect(s().view).toEqual({ s: 0, v: 1 });
    expect(s().active).toBe(12); // warm: first 12 accepted
  });
});

describe('Import', () => {
  it('↵ walks the steps, j k choose, ⌫ goes back, and the new roll opens', () => {
    vi.useFakeTimers();
    press('Ctrl+KeyI');
    expect(s().screen).toBe('import');
    press('Enter'); // choose folder
    press('Enter'); // → Roll
    press('KeyJ');
    expect(s().imp.mode).toBe('existing');
    press('KeyK');
    press('Enter'); // → Metadata
    press('Backspace');
    expect(s().imp.step).toBe(1);
    press('Enter');
    press('Enter'); // → Scan setup
    press('KeyK');
    expect(s().imp.flat).toBe('none');
    press('Enter'); // start import
    vi.advanceTimersByTime(110 * 40);
    expect(s().imp.progress).toBe(36);
    press('Enter');
    expect([s().screen, s().rollId]).toEqual(['scan', 'ek']);
    expect(curRoll(s()).name).toBe('Ektar 100 · Sep 2026');
  });
});

describe('Export dialog', () => {
  it('↵ exports the accepted frames, A exports all', () => {
    openCineStill();
    press('Ctrl+KeyE');
    expect(s().overlay).toBe('export');
    press('Enter');
    expect(s().toastMsg).toBe('Exporting 14 frames → /Users/eva/Scans/2026-09 cinestill/export');
    press('Ctrl+KeyE');
    press('KeyA');
    expect(s().toastMsg).toBe('Exporting 35 frames → /Users/eva/Scans/2026-09 cinestill/export');
  });

  it('refuses to export an offline roll', () => {
    s().openRoll('tx');
    press('Ctrl+KeyE');
    expect(s().overlay).toBe(null);
    expect(s().toastMsg).toBe('Roll is offline — locate the drive to export');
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

  it('an inner scope shadows an outer one: Esc closes the dialog before going back', () => {
    s().openRoll('pt');
    s().setOverlay('keys');
    press('Escape');
    expect([s().overlay, s().screen]).toEqual([null, 'roll']);
  });

  it('a disabled command lets the key through untouched', () => {
    s().goImport();
    expect(s().imp.step).toBe(0);
    const e = new KeyboardEvent('keydown', { key: 'Backspace', code: 'Backspace', cancelable: true });
    onKeyDown(e);
    expect(e.defaultPrevented).toBe(false);
  });

  it('keys a command passes on keep their default: Tab moves focus', () => {
    const e = new KeyboardEvent('keydown', { key: 'Tab', code: 'Tab', cancelable: true });
    onKeyDown(e);
    expect(e.defaultPrevented).toBe(false);
  });

  it('losing window focus releases held keys', () => {
    openCineStill();
    onKeyDown(new KeyboardEvent('keydown', { key: '\\', code: 'Backslash' }));
    expect(s().before).toBe(true);
    onBlur();
    expect(s().before).toBe(false);
  });
});
