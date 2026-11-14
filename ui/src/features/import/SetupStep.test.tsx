// The import's scan setup step on the rendered app and the mock (FR-IMP-06):
// the chosen flat-field's picture shows beside the choices once its check
// has come back, and follows the pick. A check that comes back after
// another flat was picked shows nothing. jsdom loads no images: a test
// says when one has.
import { act, render, screen } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { App } from '../../App';
import { backend } from '../../backend';
import type { Reply, Request } from '../../backend/contract.gen';
import { createMockBackend } from '../../backend/mock';
import { startSession } from '../../store/session';
import { press, s, settle } from '../../test/edit';

/** The sample folder's own flat-field, as the folder step finds it. */
const DETECTED = '/Users/eva/Scans/2026-09-22 ektar/DSC_0001.NEF';
/** A flat-field file the sample disk has lost. */
const MISSING = '/Users/eva/Scans/flats/flat_2026-08-21.NEF';

const picture = () => document.querySelector<HTMLElement>('[data-component="FlatFieldPicture"]')!;
const img = () => picture().querySelector('img');
const src = (flat: string) => backend().previews.flat(flat).src;

/** "Choose another file…": the mock's picker finds its sample flats in turn. */
async function pickFile() {
  act(() => screen.getByRole('radio', { name: /Choose another file/ }).click());
  await settle();
}

beforeEach(async () => {
  await startSession(() => createMockBackend());
  render(<App />);
  await settle();
  await press('Ctrl+KeyI');
});

/** The sample folder chosen, then on to the setup step. */
async function setupStep() {
  for (let i = 0; i < 4; i++) await press('Enter');
  expect(s().imp.step).toBe('setup');
}

describe('the import’s scan setup step', () => {
  it('shows the detected flat-field’s picture, and follows the pick', async () => {
    await setupStep();
    expect(img()?.getAttribute('src')).toBe(src(DETECTED));
    expect(img()?.alt).toBe('The flat-field DSC_0001.NEF');
    expect(picture().textContent).toBe('Reading the flat-field…');
    act(() => void img()!.dispatchEvent(new Event('load')));
    expect(picture().dataset.state).toBe('shown');
    expect(picture().textContent).toBe('');
    // Another file: its own picture, read anew.
    await pickFile();
    const other = s().imp.flatFile!;
    expect(other).not.toBe(DETECTED);
    expect(img()?.getAttribute('src')).toBe(src(other));
    expect(picture().dataset.state).toBe('reading');
    act(() => void img()!.dispatchEvent(new Event('error')));
    expect(picture().textContent).toBe('No picture');
    // None: no picture.
    await press('KeyJ');
    expect(s().imp.flat).toBe('none');
    expect(img()).toBeNull();
    expect(picture().textContent).toBe('No flat-field');
    // Back to the detected one, whose picture was shown before.
    await press('KeyJ');
    expect(img()?.getAttribute('src')).toBe(src(DETECTED));
  });

  it('never shows a flat’s picture while another’s check is under way', async () => {
    // Every flat's check is held until it's let go.
    const held: { flat: string; release: () => Promise<void> }[] = [];
    const call = backend().call.bind(backend());
    vi.spyOn(backend(), 'call').mockImplementation((command: Request) =>
      command.type === 'checkFlat'
        ? new Promise<Reply>((resolve, reject) =>
            held.push({ flat: command.flat, release: () => call(command).then(resolve, reject) }),
          )
        : call(command),
    );
    await setupStep();
    expect(held.map((h) => h.flat)).toEqual([DETECTED]);
    expect(img()).toBeNull();
    expect(picture().textContent).toBe('Reading the flat-field…');
    await pickFile();
    const other = s().imp.flatFile!;
    expect(held.map((h) => h.flat)).toEqual([DETECTED, other]);
    // The detected flat's check comes back late: no picture of it lands on the file picked.
    await act(() => held[0].release());
    await settle();
    expect(img()).toBeNull();
    expect(picture().dataset.state).toBe('reading');
    await act(() => held[1].release());
    await settle();
    expect(img()?.getAttribute('src')).toBe(src(other));
  });

  it('shows no picture of a flat-field that can’t be read', async () => {
    await setupStep();
    act(() => s().impSet({ flat: 'file', flatFile: MISSING }));
    await settle();
    expect(img()).toBeNull();
    expect(picture().dataset.state).toBe('unreadable');
    expect(picture().textContent).toBe('Can’t be read');
    expect(document.body.textContent).toContain('CHECK THE FLAT');
  });
});
