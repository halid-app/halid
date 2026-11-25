// The import's scan setup step on the rendered app and the mock (FR-IMP-06):
// the film's side to the camera, shown on a frame of the roll both ways
// (FR-GEO-03), and the chosen flat-field's picture, which shows beside the
// choices once the core has its check, and follows the pick. jsdom loads no
// images: a test says when one has.
import { act, fireEvent, render, screen, within } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { App } from '../../App';
import { backend } from '../../backend';
import { createMockBackend } from '../../backend/mock';
import { useData } from '../../store/data';
import { startSession } from '../../store/session';
import { press, s, settle } from '../../test/edit';

/** The sample folder's own flat-field, as the folder step finds it. */
const DETECTED = '/Users/eva/Scans/2026-09-22 ektar/DSC_0001.NEF';
/** A flat-field file the sample disk has lost. */
const MISSING = '/Users/eva/Scans/flats/flat_2026-08-21.NEF';

const picture = () => document.querySelector<HTMLElement>('[data-component="FlatFieldPicture"]')!;
/** The setup step's choices, as the core holds them. */
const chosen = () => useData.getState().importView!.chosen;
const img = () => picture().querySelector('img');
const src = (flat: string) => backend().previews.flat(flat).src;

/** "Choose another file…": the mock's picker finds its sample flats in turn. */
async function pickFile() {
  act(() => screen.getByRole('radio', { name: /Choose another file/ }).click());
  await settle();
}

/** The app on the mock, from its library or a first start, and on into an import. */
async function importing(fresh = false) {
  await startSession(() => createMockBackend({ fresh }));
  render(<App />);
  await settle();
  if (fresh) await press('Escape'); // the welcome
  await press('Ctrl+KeyI');
}

/** The sample folder chosen, then on to the setup step. */
async function setupStep() {
  for (let i = 0; i < 4; i++) await press('Enter');
  expect(s().imp.step).toBe('setup');
}

describe('the import’s scan setup step', () => {
  beforeEach(() => importing());

  it('says what a setup is before its parts: not only the flat-field (#373)', async () => {
    await setupStep();
    const about = document.querySelector('[data-part="setup-about"]')!.textContent;
    expect(about).toContain('The rig you scan with: the light, the lens, and which side of the film faces the camera.');
    expect(about).toContain('the next roll starts from it');
  });

  it('shows a frame of the roll as it will come out from either side of the film, and the import keeps the side', async () => {
    await setupStep();
    const side = () => within(screen.getByRole('radiogroup', { name: 'Film side to the camera' }));
    const chosen = () => side().getByRole('radio', { checked: true }).textContent;
    const pictures = [...document.querySelectorAll<HTMLElement>('[data-component="FilmSidePicture"]')];
    expect(pictures.map((p) => p.dataset.flipped)).toEqual(['false', 'true']);
    // One frame both ways: one from the middle of the roll, not the flat-field.
    const [shot, flipped] = pictures.map((p) => p.querySelector('[data-component="Frame"]')!);
    expect(shot.getAttribute('title')).toBe(flipped.getAttribute('title'));
    expect(shot.getAttribute('title')).toBe('DSC_0020.NEF'); // frame 19 of 36
    // The setup's side to start with: the LED stand's film faces it base side.
    expect(chosen()).toContain('Base side');
    // A setup that captures film mirrored has the emulsion side chosen.
    fireEvent.change(screen.getByRole('combobox', { name: 'Setup' }), { target: { value: 'Old light box' } });
    await settle();
    expect(chosen()).toContain('Emulsion side');
    fireEvent.change(screen.getByRole('combobox', { name: 'Setup' }), {
      target: { value: 'Copy stand · LED panel · 60mm macro 1:1' },
    });
    await settle();
    expect(chosen()).toContain('Base side');
    // H, as a frame's flip: the other side.
    await press('KeyS');
    expect(chosen()).toContain('Emulsion side');
    // The import: its scan is flipped back, and so are the stand's scans from now on.
    await press('Enter');
    await settle();
    const scan = s().imp.imported!.scan;
    const copy = Object.values(useData.getState().rolls)
      .flatMap((r) => r.scans)
      .find((e) => e.id === scan)!.summary!.setup!;
    expect([copy.id, copy.mirrored]).toEqual(['led', true]);
    expect(useData.getState().setups.find((x) => x.id === 'led')!.mirrored).toBe(true);
  });

  it('sums up the setup the frames are corrected with under its name, as the import chooses it (#367)', async () => {
    await setupStep();
    const summary = () => document.querySelector('[data-part="setup-summary"]')?.textContent;
    // The LED stand, with the folder's own flat-field.
    expect(summary()).toBe('Nikkor 60mm f/2.8 Micro · 1.0× · k1 +0.004 · flat DSC_0001.NEF');
    await press('KeyS');
    expect(summary()).toBe('Nikkor 60mm f/2.8 Micro · 1.0× · k1 +0.004 · mirrored · flat DSC_0001.NEF');
    await act(() => s().changeImport({ flat: 'none' }));
    await settle();
    expect(summary()).toBe('Nikkor 60mm f/2.8 Micro · 1.0× · k1 +0.004 · mirrored · no flat-field');
    // Another setup: its own lens and side.
    fireEvent.change(screen.getByRole('combobox', { name: 'Setup' }), { target: { value: 'Old light box' } });
    await settle();
    expect(summary()).toBe('Nikkor 55mm f/3.5 Micro · 0.8× · k1 +0.011 · mirrored · no flat-field');
  });

  it('with one setup, shows it and Change…, not a list of one (#367)', async () => {
    for (const setup of ['valoi', 'old']) await act(() => backend().call({ type: 'deleteSetup', setup }));
    await setupStep();
    expect(screen.queryByRole('combobox', { name: 'Setup' })).toBeNull();
    expect(document.querySelector('[data-part="setup-name"]')?.textContent).toBe(
      'Copy stand · LED panel · 60mm macro 1:1',
    );
    expect(document.querySelector('[data-part="setup-summary"]')?.textContent).toContain('Nikkor 60mm');
    // Change…: the library, to pick or make another for this import.
    fireEvent.click(screen.getByRole('button', { name: 'Change…' }));
    await settle();
    expect(s().setupLib?.pickFor).toBe('import');
  });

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
    const other = chosen().flatFile!;
    expect(other).not.toBe(DETECTED);
    expect(img()?.getAttribute('src')).toBe(src(other));
    expect(picture().dataset.state).toBe('reading');
    act(() => void img()!.dispatchEvent(new Event('error')));
    expect(picture().textContent).toBe('No picture');
    // None: no picture.
    await press('KeyJ');
    expect(chosen().flat).toBe('none');
    expect(img()).toBeNull();
    expect(picture().textContent).toBe('No flat-field');
    // Back to the detected one, whose picture was shown before.
    await press('KeyJ');
    expect(img()?.getAttribute('src')).toBe(src(DETECTED));
  });

  it('asks the core to check each flat-field it shows, once', async () => {
    const asked = vi.spyOn(backend(), 'call');
    const checks = () => asked.mock.calls.filter(([c]) => c.type === 'checkImportFlat').length;
    await setupStep();
    expect(checks()).toBe(1);
    expect(useData.getState().importView?.check?.type).toBe('checked');
    await pickFile();
    expect(checks()).toBe(2);
    expect(useData.getState().importView?.check?.type).toBe('checked');
    // Shown again, as it's shown: none while the shell checks the detected one again.
    await press('KeyK');
    await settle();
    expect(chosen().flat).toBe('suggested');
    expect(checks()).toBe(3);
    expect(useData.getState().importView?.check?.type).toBe('checked');
    expect(img()?.getAttribute('src')).toBe(src(DETECTED));
  });

  it('shows no picture of a flat-field that can’t be read', async () => {
    await setupStep();
    await act(() => s().changeImport({ flatFile: MISSING }));
    await settle();
    expect(img()).toBeNull();
    expect(picture().dataset.state).toBe('unreadable');
    expect(picture().textContent).toBe('Can’t be read');
    expect(document.body.textContent).toContain('CHECK THE FLAT');
  });
});

describe('the first import’s setup', () => {
  beforeEach(() => importing(true));

  it('is named after the camera, as its empty field shows, unless a name is typed (#367)', async () => {
    await setupStep();
    const field = screen.getByRole('textbox', { name: 'Setup' }) as HTMLInputElement;
    expect([field.value, field.placeholder]).toEqual(['', 'Nikon Z 6II setup']);
    // Typed and cleared again: the camera's.
    fireEvent.change(field, { target: { value: 'Copy stand' } });
    fireEvent.change(field, { target: { value: '' } });
    await settle();
    expect(field.placeholder).toBe('Nikon Z 6II setup');
    await press('Enter');
    await settle();
    expect(useData.getState().setups.map((x) => x.name)).toEqual(['Nikon Z 6II setup']);
  });
});
