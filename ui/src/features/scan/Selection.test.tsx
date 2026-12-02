// Several frames (FR-ROLL-03, FR-GEO-08): what goes to every one of them is one undo.
import { act, fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { App } from '../../App';
import { runCommand } from '../../commands';
import { paletteContext, paletteItems } from '../../commands/palette';
import { selectedFrames } from '../../store/selection';
import { d, press, s, settle } from '../../test/edit';

const edits = (from: number, to: number) =>
  d()
    .open!.frameIds.slice(from, to + 1)
    .map((id) => d().frames[id].edit);
const steps = (from: number, to: number) => edits(from, to).map((e) => [e.lab.d, e.lab.m]);
const underlined = () => document.querySelectorAll('[data-component="EdgePrint"] .border-fg-soft').length;

/** Review of the CineStill roll at frame 16 (D+2 M−1), its settings copied. */
async function review() {
  await s().openScan('cs', 15);
  render(<App />);
  await settle();
  await act(() => s().copySettings());
}

describe('several frames', () => {
  it('⇧→ ×3 selects four frames; in Edit, a paste changes all four, as one undo', async () => {
    await review();
    await act(async () => s().go(19)); // frame 20, at auto
    for (let i = 0; i < 3; i++) await press('Shift+ArrowRight');
    expect(selectedFrames(s())).toHaveLength(4);
    expect(s().active).toBe(22);
    expect(document.querySelector('[data-part="selected"]')?.textContent).toBe('4 SELECTED');
    // All four, the active one too: its ▲ says which it is, not an orange line.
    expect(underlined()).toBe(4);
    await press('KeyZ');
    expect(selectedFrames(s())).toHaveLength(4);
    // Edit says so too: the paste goes to them all.
    expect(document.querySelector('[data-component="SidebarFrame"] [data-part="selected"]')?.textContent).toBe(
      '4 SELECTED',
    );
    await act(async () => void runCommand('frame.paste'));
    await settle();
    expect(steps(19, 22)).toEqual([
      [2, -1],
      [2, -1],
      [2, -1],
      [2, -1],
    ]);
    expect(s().toastMsg).toMatch(/^Pasted to frames 20–23/);
    await press('Ctrl+KeyZ');
    expect(steps(19, 22)).toEqual([
      [0, 0],
      [0, 0],
      [0, 0],
      [0, 0],
    ]);
  });

  it('Esc, or a move without Shift, leaves one frame selected; Esc then is the page’s', async () => {
    await review();
    await press('Shift+ArrowLeft');
    await press('Shift+ArrowLeft');
    expect(selectedFrames(s())).toHaveLength(3);
    await press('Escape');
    expect(s().selection).toBeNull();
    expect(s().screen).toBe('scan');
    await press('Shift+ArrowDown');
    expect(selectedFrames(s())).toHaveLength(7);
    await press('ArrowRight');
    expect(s().selection).toBeNull();
    await press('Shift+End');
    expect(selectedFrames(s()).at(-1)).toBe(d().open!.frameIds.at(-1));
  });

  it('Sync selection takes the active frame’s settings to the others, the clipboard left as it is', async () => {
    await review();
    await press('Shift+ArrowRight');
    await press('Shift+ArrowRight');
    // The active frame is the last: frame 18. Sync from frame 16 instead: select from 18 back to 16.
    await press('Escape');
    await act(async () => s().go(17));
    await press('Shift+ArrowLeft');
    await press('Shift+ArrowLeft');
    // Edit's, from the palette: Review's doesn't offer it.
    const offered = () => paletteItems(paletteContext(s(), d())).some((i) => i.command === 'select.sync');
    expect(offered()).toBe(false);
    await press('KeyZ');
    expect(offered()).toBe(true);
    await act(async () => void runCommand('select.sync'));
    await settle();
    expect(steps(15, 17)).toEqual([
      [2, -1],
      [2, -1],
      [2, -1],
    ]);
    expect(d().clipboard?.index).toBe(16);
  });

  it('export’s “this frame” is the selection', async () => {
    await review();
    await press('Shift+ArrowRight');
    await press('Shift+ArrowRight');
    await press('Ctrl+Shift+KeyE');
    expect(s().exportPlan?.scope).toEqual({ type: 'frames', frames: selectedFrames(s()) });
    expect(screen.getByRole('button', { name: 'These 3 frames' })).toBeTruthy();
  });

  it('the Frame tab puts the frame’s crop and rotation on the selected frames, or every frame, as one undo', async () => {
    await review();
    await press('Shift+ArrowRight');
    await press('KeyZ');
    await press('Digit4');
    await press('BracketRight'); // a quarter turn on frame 17, the active one
    const turns = (from: number, to: number) => edits(from, to).map((e) => e.geometry.rotate90);
    expect(turns(15, 16)).toEqual([0, 1]);
    fireEvent.click(screen.getByRole('button', { name: 'The 2 selected' }));
    await settle();
    expect(turns(15, 16)).toEqual([1, 1]);
    // It changes every frame: its ALL tag says so; the selection's has none.
    expect(screen.getByRole('button', { name: /^Every frame/ }).textContent).toMatch(/ALL$/);
    expect(screen.getByRole('button', { name: 'The 2 selected' }).textContent).not.toContain('ALL');
    fireEvent.click(screen.getByRole('button', { name: /^Every frame/ }));
    await settle();
    expect(s().toastMsg).toBe('Frame 17’s crop and rotation on every frame · Ctrl Z undoes');
    expect(edits(0, d().open!.frameIds.length - 1).every((e) => e.geometry.rotate90 === 1)).toBe(true);
    // Undo from the frame it came from takes back every frame's: the selection's stay.
    await press('Ctrl+KeyZ');
    expect(turns(0, 1)).toEqual([0, 0]);
    expect(turns(15, 16)).toEqual([1, 1]);
  });
});
