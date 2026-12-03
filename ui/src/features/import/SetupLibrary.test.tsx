// The scan-setup library by keyboard and its buttons (FR-LENS-02, -03), on the rendered app and the mock.
import { act, fireEvent, render, screen, within } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { App } from '../../App';
import { runCommand } from '../../commands';
import { useData } from '../../store/data';
import { d, press, s, settle } from '../../test/edit';

/** The mock's file picker: a flat with problems, then a good one. */
const PICKED_FLATS = ['/Users/eva/Scans/flats/flat_2026-10-02.NEF', '/Users/eva/Scans/flats/flat_2026-10-02b.NEF'];

const setup = (name: string) => d().setups.find((x) => x.name.startsWith(name))!;
/** A scan's own copy of its setup, as the library has it. */
const copyOf = (scan: string) =>
  Object.values(d().rolls)
    .flatMap((r) => r.scans)
    .find((e) => e.id === scan)!.summary!.setup!;
const library = () => document.querySelector('[data-component="SetupLibrary"]');
const click = async (name: string | RegExp) => {
  fireEvent.click(screen.getByRole('button', { name }));
  await settle();
};

async function start() {
  render(<App />);
  await settle();
}

describe('the scan-setup library', () => {
  it('says what a setup is, and how to make one, while there are none', async () => {
    await start();
    act(() => useData.setState({ setups: [] }));
    await act(async () => runCommand('setups.open'));
    expect(library()?.textContent).toContain('NO SETUPS YET');
    expect(library()?.textContent).toContain('Make one with New setup, or at your next import');
  });

  it('opens on the last used setup; ↑ ↓ j k choose, N makes one, ↵ edits its name', async () => {
    await start();
    await act(async () => runCommand('setups.open'));
    expect(library()?.textContent).toContain('Scan setups');
    expect(s().setupLib?.selected).toBe('led');
    await press('ArrowDown');
    await press('KeyJ');
    expect(s().setupLib?.selected).toBe('old');
    await press('KeyK');
    expect(s().setupLib?.selected).toBe('valoi');
    // New: last, never used, its name selected to type over.
    await press('KeyN');
    await act(() => new Promise((r) => setTimeout(r, 0)));
    expect(d().setups.map((x) => x.name)).toEqual([
      'Copy stand · LED panel · 60mm macro 1:1',
      'Copy stand · Valoi',
      'Old light box',
      'New setup',
    ]);
    const name = document.activeElement as HTMLInputElement;
    expect(name.id).toBe('setup-name');
    fireEvent.change(name, { target: { value: 'Copy stand · tubes' } });
    await settle();
    expect(d().setups[3].name).toBe('Copy stand · tubes');
    // A name another setup has waits, unsaved, until it's typed through.
    fireEvent.change(name, { target: { value: 'Old light box' } });
    await settle();
    expect(d().setups[3].name).toBe('Copy stand · tubes');
    await press('Escape'); // out of the field
    await press('ArrowUp');
    await press('Enter'); // the name, to edit
    expect(document.activeElement?.id).toBe('setup-name');
    await press('Escape');
    await press('Escape');
    expect(library()).toBeNull();
  });

  it('opens from Preferences, over it: Esc goes back there (#367)', async () => {
    await start();
    await press('Ctrl+Comma');
    expect(document.querySelector('[data-component="PreferencesSheet"]')?.textContent).toContain('ROLLS');
    expect(screen.getByText(/^3 setups · the rig you scan with/)).toBeTruthy();
    await click('Scan setups…');
    expect(s().overlay).toBe('setups');
    expect(library()?.textContent).toContain('Scan setups');
    expect(s().setupLib?.pickFor).toBeNull();
    await press('Escape');
    expect(s().overlay).toBe('prefs');
    await press('Escape');
    expect(s().overlay).toBeNull();
    // Opened from anywhere else, it closes to what was there.
    await act(async () => runCommand('setups.open'));
    await press('Escape');
    expect(s().overlay).toBeNull();
  });

  it('editing a setup leaves its scans as they were', async () => {
    await start();
    await act(async () => runCommand('setups.open'));
    fireEvent.change(screen.getByLabelText('Distortion k1'), { target: { value: '+0.010' } });
    fireEvent.change(screen.getByLabelText('Magnification'), { target: { value: '0.9×' } });
    await settle();
    // f32 in the core.
    expect(setup('Copy stand · LED').k1).toBeCloseTo(0.01);
    expect(setup('Copy stand · LED').magnification).toBeCloseTo(0.9);
    expect(copyOf('pt-2').k1).toBeCloseTo(0.004);
    expect(copyOf('pt-2').magnification).toBe(1);
    // Mirrored (FR-GEO-03): shown on its row, and its scans keep theirs too.
    fireEvent.click(within(screen.getByRole('group', { name: 'Mirrored' })).getByRole('button', { name: 'Yes' }));
    await settle();
    expect(setup('Copy stand · LED').mirrored).toBe(true);
    expect(document.getElementById('setup-led')?.textContent).toContain('k1 +0.010 · mirrored');
    expect(copyOf('pt-2').mirrored).toBe(false);
  });

  it('a new flat-field is checked against the scans: one with problems, then a good one', async () => {
    await start();
    await act(async () => runCommand('setups.open'));
    await click('Replace flat…');
    const check = () => document.querySelector('[data-component="FlatFieldCheck"]')!.textContent;
    expect(check()).toContain('NEW FILE · CHECKEDflat_2026-10-02.NEFUNDEREXPOSED');
    expect(check()).toContain('Underexposed — the brightest channel reaches 41% of full scale; aim for 60–80%.');
    expect(check()).toContain('Different orientation from the scans — the flat is portrait, the scans are landscape.');
    await click('Choose another…');
    expect(check()).toContain('Exposure 72% of full scale');
    expect(check()).toContain('Same camera (Nikon Z 6II), size and orientation as the scans');
    await click('Use this flat');
    expect(setup('Copy stand · LED').flatField).toBe(PICKED_FLATS[1]);
    expect(copyOf('pt-2').flatField).toBe('/Users/eva/Scans/flats/flat_2026-08.NEF');
    expect(s().toastMsg).toBe(
      'New flat-field for “Copy stand · LED panel · 60mm macro 1:1” — scans made with it ask whether to use it when they’re next opened',
    );
  });

  it('delete asks first, and the scans made with it keep their copy', async () => {
    await start();
    await act(async () => runCommand('setups.open'));
    await press('ArrowDown'); // Valoi: CineStill's
    await click('Delete setup…');
    await click('Delete — 1 scan keeps its copy');
    expect(d().setups.map((x) => x.id)).toEqual(['led', 'old']);
    expect(copyOf('cs-1').name).toBe('Copy stand · Valoi');
    expect(s().toastMsg).toBe('Deleted “Copy stand · Valoi” — scans made with it keep their own copy');
  });
});

describe('a scan’s setup on the roll page', () => {
  it('U picks another; ↵ confirms, and every variant renders with it', async () => {
    await start();
    await press('KeyJ'); // Portra
    await press('Enter'); // its roll page, Scan 2 selected
    await press('KeyU');
    expect(library()?.textContent).toContain('Change setup · Scan 2');
    expect(s().setupLib?.selected).toBe('led');
    await press('Enter');
    expect(s().toastMsg).toBe('Scan 2 already uses this setup');
    await press('ArrowDown');
    await press('ArrowDown');
    await press('Enter');
    const dialog = document.querySelector('[data-component="Dialog"]')!.textContent;
    expect(dialog).toContain('Change Scan 2 to “Old light box”?');
    expect(dialog).toContain('Portra 400 · Aug 2026 · 36 frames × 2 variants');
    expect(dialog).toContain('Its flat-field is CLIPPED.');
    await press('Enter');
    expect(copyOf('pt-2').id).toBe('old');
    expect(copyOf('pt-2').k1).toBeCloseTo(0.011);
    expect(copyOf('pt-2').mirrored).toBe(true);
    const cards = [...document.querySelectorAll('[data-component="ScanCard"]')];
    expect(cards.map((c) => c.textContent?.includes('0.8× · mirrored'))).toEqual([true, true]);
    expect(s().toastMsg).toBe('Scan 2 now uses “Old light box” — rendering 36 frames × 2 variants');
    expect(d().setups[0].id).toBe('old');
  });

  it('its own setup, mirrored since, is taken as it is now; unchanged, it already has it', async () => {
    await start();
    await press('KeyJ'); // Portra
    await press('Enter'); // its roll page, Scan 2 selected
    await press('KeyU');
    expect(s().setupLib?.selected).toBe('led');
    fireEvent.click(within(screen.getByRole('group', { name: 'Mirrored' })).getByRole('button', { name: 'Yes' }));
    await settle();
    await press('Enter');
    const dialog = document.querySelector('[data-component="Dialog"]')!.textContent;
    expect(dialog).toContain('Render Scan 2 again with “Copy stand · LED panel · 60mm macro 1:1” as it is now?');
    expect(dialog).toContain('flat-field, distortion and mirror');
    await press('Enter');
    expect(copyOf('pt-2').mirrored).toBe(true);
    expect(s().toastMsg).toBe(
      'Scan 2 now uses “Copy stand · LED panel · 60mm macro 1:1” as it is — rendering 36 frames × 2 variants',
    );
    await press('KeyU');
    await press('Enter');
    expect(s().toastMsg).toBe('Scan 2 already uses this setup');
  });

  it('a missing flat-field shows, and Locate… points the scan to where it is', async () => {
    await start();
    await press('KeyJ');
    await press('Enter');
    const card = () => [...document.querySelectorAll('[data-component="ScanCard"]')][1].textContent!;
    expect(card()).toContain('FLAT-FIELD MISSING');
    await click('Locate flat-field…');
    expect(copyOf('pt-1').flatField).toBe(PICKED_FLATS[0]);
    expect(card()).not.toContain('MISSING');
    expect(s().toastMsg).toMatch(/^Found flat_2026-10-02\.NEF — Scan 1 relinked\. Underexposed/);
  });
});

describe('the import’s setup', () => {
  it('Manage setups… picks it from the library', async () => {
    await start();
    await press('Ctrl+KeyI');
    await press('Enter'); // the folder
    await press('KeyU'); // its setup, a repeat roll's line on the folder step (FR-IMP-11)
    await click('Manage setups…');
    expect(library()?.textContent).toContain('Choose a scan setup');
    await press('ArrowDown');
    await press('Enter');
    expect(d().importView?.setup).toBe('Copy stand · Valoi');
    expect(s().toastMsg).toBe('Setup for this import: Copy stand · Valoi');
    expect(library()).toBeNull();
  });
});
