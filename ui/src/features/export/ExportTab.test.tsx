// Edit's Export tab (FR-EXP-01, -02, -04, -06, -07, -10; v7's ExportSettings),
// on the rendered app and the mock backend (the real core, as WebAssembly).
import { act, fireEvent, render } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { App } from '../../App';
import { useApp } from '../../store/app';
import { d, openEdit, press, s, settle } from '../../test/edit';

const tab = () => document.querySelector('[data-component="SidebarControls"]')!.textContent!;
const set = async (control: Parameters<ReturnType<typeof s>['setPreference']>[0], value: string | number | boolean) => {
  await act(() => s().setPreference(control, { type: 'set', value }));
  await settle();
};
const field = () => document.querySelector<HTMLInputElement>('[data-ctl="exportTemplate"]')!;
/** Type into the file name field, the caret at the end. */
async function type(text: string) {
  act(() => field().focus());
  fireEvent.change(field(), { target: { value: text } });
  await settle();
}

describe('the Export tab', () => {
  it('shows the settings that apply, from the registry', async () => {
    await openEdit('Export');
    expect(tab()).toContain('Your settings — every export, from any roll, uses them.');
    expect(tab()).toContain('Compression');
    expect(tab()).not.toContain('Quality');
    await set('exportFormat', 'jpeg');
    expect(tab()).toContain('Quality');
    expect(tab()).not.toContain('Compression');
    expect(document.querySelector('[data-component="NumberControl"]')).toBeNull();
    await set('exportSize', 'longEdge');
    expect(document.querySelector('[data-component="NumberControl"] input')?.getAttribute('value')).toBe('3000 px');
  });

  it('carries the metadata unless it’s turned off (FR-EXP-07)', async () => {
    await openEdit('Export');
    const row = () => document.querySelector('[data-ctl="exportMetadata"]')!;
    expect(row().closest('[data-component="ControlRow"]')?.textContent ?? row().textContent).toContain('On');
    expect(d().preferenceValues.exportMetadata).toBe(true);
    await set('exportMetadata', false);
    expect(d().preferenceValues.exportMetadata).toBe(false);
    expect(tab()).toContain('Metadata');
  });

  it('names the frame on show by the template, and says where it goes', async () => {
    await openEdit('Export');
    expect(tab()).toContain('→ dsc_0016.tif');
    expect(tab()).toContain('frame 16');
    expect(document.querySelector('[data-component="DestinationPath"]')?.getAttribute('title') ?? '').toBe('');
    expect(document.querySelector('[data-component="DestinationPath"] span[title]')?.getAttribute('title')).toBe(
      '/Users/eva/Scans/2026-09 cinestill/export',
    );
    await set('exportTemplate', '{roll}_{frame:02}');
    expect(tab()).toContain('→ cinestill_400d_sep_2026_16.tif');
  });

  it('{ opens the token list: ↓ chooses, ↵ inserts; a broken template says what and where', async () => {
    await openEdit('Export');
    await type('{roll}_{');
    expect(document.querySelector('[data-component="TokenCompletion"]')).not.toBeNull();
    await press('ArrowDown');
    await press('Enter');
    expect(s().templateEdit.text).toBe('{roll}_{roll}');
    expect(d().preferenceValues.exportTemplate).toBe('{roll}_{roll}');
    expect(document.querySelector('[data-component="TokenCompletion"]')).toBeNull();
    // Esc closes the list, and leaves the text.
    await type('{roll}_{f');
    await press('Escape');
    expect(document.querySelector('[data-component="TokenCompletion"]')).toBeNull();
    expect(field().value).toBe('{roll}_{f');
    await type('{rol}_{frame:02}');
    act(() => field().blur());
    await act(() => s().refreshNamePreview());
    await settle();
    const error = document.querySelector('[data-component="TemplateError"]')!.textContent!;
    expect(error).toContain('NAME ERROR');
    expect(error).toContain('Unknown token {rol} — did you mean {roll}?');
    expect(error).toContain('characters 1–5');
  });

  it('a token chip inserts at the caret', async () => {
    await openEdit('Export');
    await type('x_');
    const chip = [...document.querySelectorAll<HTMLButtonElement>('[data-component="TokenList"] button')].find(
      (b) => b.textContent === '{n}',
    )!;
    act(() => chip.click());
    await settle();
    expect(d().preferenceValues.exportTemplate).toBe('x_{n}');
  });

  it('a folder is chosen with the system’s picker; a read-only drive says so', async () => {
    // v7's Harbour: its scan's folder is on a read-only drive.
    await s().openScan('hp2', 0);
    useApp.setState({ screen: 'detail' });
    render(<App />);
    await settle();
    await press('Digit5');
    expect(document.querySelector('[data-component="DestinationPath"]')?.textContent).toContain('read-only drive');
    await act(() => s().chooseExportFolder());
    await settle();
    expect(d().preferenceValues.exportDestination).toBe('folder');
    expect(d().preferenceValues.exportFolder).toBeTruthy();
    expect(document.querySelector('[data-component="DestinationPath"]')?.textContent).not.toContain('read-only drive');
  });

  it('Ctrl ⇧ E exports the frame on show', async () => {
    await openEdit('Export');
    await press('Ctrl+Shift+KeyE');
    expect(s().overlay).toBe('export');
    expect(s().exportPlan?.offers.map((o) => o.offer)).toEqual([{ type: 'frame', frame: 'f016' }]);
  });
});
