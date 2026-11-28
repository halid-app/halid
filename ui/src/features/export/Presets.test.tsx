// Export presets (FR-EXP-08) on the rendered app and the mock.
import { act, fireEvent, render, screen, within } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { App } from '../../App';
import { backend } from '../../backend';
import { runCommand } from '../../commands';
import { useApp } from '../../store/app';
import { d, openEdit, press, s, settle } from '../../test/edit';

const tab = () => document.querySelector('[data-component="SidebarControls"]')!.textContent!;
const click = async (name: string | RegExp, inGroup?: string) => {
  const scope = inGroup ? within(screen.getByRole('group', { name: inGroup })) : screen;
  fireEvent.click(scope.getByRole('button', { name }));
  await settle();
};
const settings = () => d().preferences!.export;
const chosen = () => d().preferences!.exportPreset;

/** Name the new item in the open library, as typed, and close it. */
async function name(text: string) {
  await act(() => new Promise((r) => setTimeout(r, 0)));
  fireEvent.change(document.activeElement!, { target: { value: text } });
  await press('Enter');
  await press('Escape');
}

describe('export presets', () => {
  it('the Export tab: saved from the settings, marked when one moves, saved again, and chosen', async () => {
    await openEdit('Export');
    await click('Save as a preset…');
    expect(document.activeElement?.id).toBe('named-name');
    await name('Archive');
    expect(d().exportPresets.map((p) => p.name)).toEqual(['Archive']);
    expect(chosen()).toBe('Archive');
    expect(tab()).not.toContain('Changed since it was chosen');
    // A setting moved: the preset stays, and the tab says so.
    await click('JPEG 8-bit', 'Format');
    expect(d().exportPresets[0].settings.format).toBe('tiff16');
    expect(tab()).toContain('Changed since it was chosen');
    // Saved as a new one, it's the chosen one.
    await click('Save as new…');
    await name('Web');
    expect([chosen(), d().presetChanged, d().exportPresets[1].settings.format]).toEqual(['Web', false, 'jpeg']);
    // Choosing sets every setting; None leaves them.
    await click('Archive', 'Preset');
    expect([settings().format, chosen()]).toEqual(['tiff16', 'Archive']);
    await click('sRGB', 'Colour space');
    await click('Save “Archive”');
    expect([d().exportPresets[0].settings.space, d().presetChanged]).toEqual(['srgb', false]);
    expect(s().toastMsg).toBe('The settings in use are “Archive” now');
    await click('None', 'Preset');
    expect([settings().space, chosen()]).toEqual(['srgb', null]);
  });

  it('the library: ↓ moves, R renames, ⌫ twice deletes; the settings in use stay', async () => {
    render(<App />);
    await settle();
    await act(() => backend().call({ type: 'createExportPreset', name: 'Archive' }));
    await act(() => backend().call({ type: 'createExportPreset', name: 'Web' }));
    await settle();
    await act(async () => runCommand('presets.open'));
    await settle();
    const dialog = () => document.querySelector('[data-component="PresetLibrary"]')!.textContent!;
    expect(dialog()).toContain('FormatTIFF 16-bit · Deflate · lossless');
    expect(dialog()).toContain('WhereBeside the RAW files');
    await press('ArrowDown');
    await press('KeyR');
    expect(document.activeElement?.id).toBe('named-name');
    fireEvent.change(document.activeElement!, { target: { value: 'Web, small' } });
    await press('Enter');
    expect(d().exportPresets.map((p) => p.name)).toEqual(['Archive', 'Web, small']);
    expect(chosen()).toBe('Web, small');
    // A name another has: refused, and the field shows its own again.
    await press('KeyR');
    fireEvent.change(document.activeElement!, { target: { value: 'Archive' } });
    await press('Enter');
    expect(d().exportPresets.map((p) => p.name)).toEqual(['Archive', 'Web, small']);
    expect((document.getElementById('named-name') as HTMLInputElement).value).toBe('Web, small');
    await press('Backspace');
    await press('Backspace');
    expect(d().exportPresets.map((p) => p.name)).toEqual(['Archive']);
    expect(chosen()).toBeNull();
    expect(s().toastMsg).toBe('Deleted the preset “Web, small” — the settings in use stay');
  });

  it('↵ uses the selected preset, and closes the library (FR-EXP-08)', async () => {
    render(<App />);
    await settle();
    await act(() => backend().call({ type: 'createExportPreset', name: 'Archive' }));
    await act(() => backend().call({ type: 'chooseExportPreset', preset: null }));
    await settle();
    await act(async () => runCommand('presets.open'));
    await settle();
    expect(document.querySelector('[data-component="PresetLibrary"]')!.textContent).toContain('↵ use it');
    await press('Enter');
    expect(chosen()).toBe('Archive');
    expect(s().overlay).toBe(null);
    expect(s().toastMsg).toBe('Every export setting is “Archive”’s now');
  });

  it('the export dialog’s settings choose one too', async () => {
    await openEdit();
    await act(() => backend().call({ type: 'createExportPreset', name: 'Archive' }));
    await act(async () => {
      await s().openExport();
      useApp.setState({ exportSettingsOpen: true });
    });
    await settle();
    expect(within(screen.getByRole('group', { name: 'Preset' })).getByRole('button', { name: 'Archive' })).toBeTruthy();
    const line = () => document.querySelector('[data-component="ExportSettingsLine"]')!.textContent;
    expect(line()).toContain('Archive · TIFF 16-bit · Adobe RGB · full size');
    fireEvent.click(within(screen.getByRole('group', { name: 'Format' })).getByRole('button', { name: 'JPEG 8-bit' }));
    await settle();
    expect(line()).toContain('Archive, changed · JPEG 92');
  });
});
