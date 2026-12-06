// The import's steps on the rendered app and the mock: what it starts from, what ↵ and the arrows do, and leaving it.
import { act, fireEvent, render, screen, within } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { App } from '../../App';
import { createMockBackend } from '../../backend/mock';
import { fmt } from '../../domain/formats';
import { choiceOptions, importNext, initialImport, shownFlat } from '../../store/import';
import { startSession } from '../../store/session';
import { d, press, s, settle } from '../../test/edit';

async function importing(fresh = false) {
  await startSession(() => createMockBackend({ fresh }));
  render(<App />);
  await settle();
  if (fresh) await press('Escape'); // the welcome
  await press('Ctrl+KeyI');
}

/** From the folder step, the mock's picker choosing its sample folder: a repeat roll's, so the steps are its setup's way. */
async function toStep(step: 'roll' | 'metadata' | 'setup') {
  await press('Enter');
  await press('KeyU');
  for (let i = { setup: 0, metadata: 1, roll: 2 }[step]; i > 0; i--) await press('Backspace');
  expect(s().imp.step).toBe(step);
}

const part = (name: string) => document.querySelector(`[data-part="${name}"]`)?.textContent ?? null;
/** The rail's steps the page on show holds, by name. */
const held = () =>
  [...document.querySelectorAll('[data-part="on-this-page"] button')].map((b) => b.textContent?.slice(1));

describe('a repeat roll (FR-IMP-11)', () => {
  it('imports from the folder step: its metadata inline, its setup a line, the summary, and ↵ starts', async () => {
    await importing();
    await press('Enter');
    expect(s().imp.step).toBe('folder');
    // It says why the page holds it all, and the rail marks the steps it holds.
    expect(part('folder-head')).toContain('REPEAT ROLL');
    expect(held()).toEqual(['Folder', 'Roll', 'Metadata', 'Scan setup']);
    expect(part('setup-line')).toContain(d().importView!.setup);
    // Nothing names it yet: the summary doesn't quote the stand-in, "Roll" (#624).
    expect(part('import-summary')).toContain('36 frames → new roll · ');
    act(() => s().impSet({ from: '3 Mar 2025' }));
    await settle();
    expect(part('import-summary')).toContain('36 frames → new roll “Roll · Mar 2025” · ');
    act(() => s().impSet({ from: '' }));
    expect(part('import-summary')).toContain('Base side · flat DSC_0001.NEF');
    expect(screen.getByRole('button', { name: /Start import/ })).toBeTruthy();
    const camera = screen.getByRole('textbox', { name: 'Film camera' });
    act(() => camera.focus());
    fireEvent.change(camera, { target: { value: 'Mamiya 7' } });
    await press('Escape'); // the suggestions
    await press('Enter');
    expect(s().imp.step).toBe('progress');
    await settle();
    expect(d().rolls[s().imp.imported!.roll].camera).toBe('Mamiya 7');
  });

  it('U goes to its setup step, from which the other steps are reachable', async () => {
    await importing();
    await press('Enter');
    await press('KeyU');
    expect(s().imp.step).toBe('setup');
    await press('Backspace');
    expect(s().imp.step).toBe('metadata');
  });

  it('offers the ways out of a flat-field its check found fault with, as the setup step does (FR-IMP-06)', async () => {
    await importing();
    await press('Enter');
    await act(() => s().changeImport({ flatFile: '/Users/eva/Scans/flats/flat_2026-08-21.NEF' }));
    await settle();
    expect(part('setup-line')).toContain('CHECK THE FLAT');
    act(() => screen.getByRole('button', { name: 'Import without one' }).click());
    await settle();
    expect(d().importView!.chosen.flat).toBe('none');
    expect(s().imp.step).toBe('folder');
  });

  it('a first roll goes through the steps', async () => {
    await importing(true);
    await press('Enter');
    expect(part('setup-line')).toBeNull();
    expect(part('folder-head')).toContain('Your first roll goes through each step');
    expect(held()).toEqual(['Folder']);
    await press('Enter');
    expect(s().imp.step).toBe('roll');
  });
});

describe('a new roll’s format (FR-LIB-06)', () => {
  it('starts as the last roll’s, says so until one is chosen, and the summary names it', async () => {
    await importing();
    await toStep('metadata');
    const last = d().rolls[d().order[0]];
    expect(s().imp.format).toBeNull();
    expect(part('format-from')).toBe(`From your last roll, ${last.name}`);
    await press('Enter');
    expect(part('import-summary')).toContain(` · ${fmt(last.format).label}`);
    expect(part('import-summary')).toContain('Your RAW files aren’t changed');
    await press('Backspace');
    act(() =>
      within(screen.getByRole('group', { name: 'Format' }))
        .getByRole('button', { name: '6×9' })
        .click(),
    );
    expect(s().imp.format).toBe('6x9');
    expect(part('format-from')).toBeNull();
  });

  it('is 35mm for the library’s first, said as not chosen; nor is a scan of a roll offered', async () => {
    await importing(true);
    await press('Enter');
    await press('Enter');
    const existing = screen.getByRole('radio', { name: /Add as a new scan of an existing roll/ });
    expect((existing as HTMLButtonElement).disabled).toBe(true);
    expect(existing.textContent).toContain('no rolls in your library yet');
    await press('KeyJ');
    expect(s().imp.mode).toBe('new');
    await press('Enter');
    expect(part('format-from')).toBe('Not chosen yet: it sets every frame’s crop');
    const format = within(screen.getByRole('group', { name: 'Format' }));
    expect(format.getByRole('button', { name: '35mm' }).getAttribute('aria-pressed')).toBe('true');
  });
});

describe('the metadata step', () => {
  it('says a date it can’t read as it’s typed, and ↵ doesn’t go on without it', async () => {
    await importing();
    await toStep('metadata');
    const date = screen.getByRole('textbox', { name: 'Scan date' });
    act(() => date.focus());
    fireEvent.change(date, { target: { value: '27/11/2026' } });
    expect(part('date-unread')).toMatch(/^Can’t read it: type it as \d{1,2} \w{3} \d{4}$/);
    await press('Enter');
    expect(s().imp.step).toBe('metadata');
    expect(s().toastMsg).toMatch(/^Can’t read the scan date “27\/11\/2026”: type it as/);
    // ↵ in a text field commits it and continues.
    act(() => date.focus());
    fireEvent.change(date, { target: { value: '27 Nov 2026' } });
    await press('Enter');
    expect(s().imp).toMatchObject({ step: 'setup', scanDate: '27 Nov 2026' });
  });
});

describe('the roll’s name (FR-IMP-07)', () => {
  it('shows the name it would get, and a name typed is the summary’s and the roll’s', async () => {
    await importing();
    await press('Enter');
    const name = screen.getByRole<HTMLInputElement>('textbox', { name: 'Name' });
    expect(name.value).toBe('');
    expect(name.placeholder).toBe('Roll');
    act(() => s().impSet({ from: '3 Mar 2025' }));
    await settle();
    expect(name.placeholder).toBe('Roll · Mar 2025');
    act(() => s().impSet({ stock: d().rolls[d().order[0]].stock }));
    await settle();
    expect(name.placeholder).toBe('CineStill 400D · Mar 2025');
    expect(part('import-summary')).toContain('new roll “CineStill 400D · Mar 2025” · ');
    act(() => name.focus());
    fireEvent.change(name, { target: { value: 'Harbour' } });
    expect(part('import-summary')).toContain('new roll “Harbour” · ');
    await press('Enter');
    await settle();
    expect(d().rolls[s().imp.imported!.roll].name).toBe('Harbour');
  });

  it('isn’t asked of a new scan of a roll, which keeps its name', async () => {
    await importing();
    await toStep('roll');
    await press('KeyJ');
    expect(s().imp.mode).toBe('existing');
    await press('Enter');
    expect(s().imp.step).toBe('metadata');
    expect(screen.queryByRole('textbox', { name: 'Name' })).toBeNull();
  });
});

describe('the metadata step’s Format', () => {
  it('is one Tab stop: the arrows move it, round its ends, and ↵ goes on', async () => {
    await importing(true);
    await press('Enter');
    await press('Enter');
    await press('Enter');
    expect(s().imp.step).toBe('metadata');
    const group = document.querySelector<HTMLElement>('[data-choice="format"]')!;
    expect(group.tabIndex).toBe(0);
    expect(
      within(group)
        .getAllByRole('button')
        .every((b) => b.tabIndex === -1),
    ).toBe(true);
    const options = within(group).getAllByRole('button');
    const pressed = () => options.findIndex((b) => b.getAttribute('aria-pressed') === 'true');
    expect(pressed()).toBe(0);
    act(() => group.focus());
    await press('ArrowRight');
    expect(pressed()).toBe(1);
    await press('ArrowUp');
    await press('ArrowUp');
    expect(pressed()).toBe(options.length - 1);
    const chosen = s().imp.format;
    await press('Enter');
    expect(s().imp.step).toBe('setup');
    expect(s().imp.format).toBe(chosen);
  });
});

describe('the setup step’s choices', () => {
  it('the arrows move the focused group, and only it', async () => {
    await importing();
    await toStep('setup');
    const side = within(screen.getByRole('radiogroup', { name: 'Film side to the camera' }));
    const flat = () => d().importView!.chosen.flat;
    // One Tab stop a group: the card chosen.
    expect(side.getAllByRole('radio').map((r) => r.tabIndex)).toEqual([0, -1]);
    act(() => side.getByRole('radio', { name: /Base side/ }).focus());
    await press('ArrowRight');
    expect(d().importView!.mirrored).toBe(true);
    expect(flat()).toBe('suggested');
    expect(document.activeElement).toBe(side.getByRole('radio', { name: /Emulsion side/ }));
    // Nothing focused: the step's own choice, the flat-field.
    act(() => (document.activeElement as HTMLElement).blur());
    await press('ArrowDown');
    expect(flat()).toBe('file');
    expect(d().importView!.mirrored).toBe(true);
    expect(screen.getByRole('button', { name: /Choose file…/ })).toBeTruthy();
  });
});

describe('the flat-field’s choices (FR-IMP-06)', () => {
  it('with none found, offer one that says so, and show it chosen', () => {
    const view = { suggested: null, chosen: { flat: 'suggested' } } as unknown as NonNullable<
      Parameters<typeof shownFlat>[0]
    >;
    expect(choiceOptions('flat', { order: [], importView: view })).toEqual(['file', 'none']);
    expect(shownFlat(view)).toBe('none');
    expect(choiceOptions('mode', { order: [], importView: view })).toEqual(['new']);
  });
});

describe('leaving the import', () => {
  it('keeps it: Esc says so, and Ctrl+I comes back to where it stopped', async () => {
    await importing();
    await toStep('setup');
    await press('Escape');
    expect(s().screen).toBe('library');
    expect(s().toastMsg).toMatch(/^Import kept: .+ goes back to it$/);
    await press('Ctrl+KeyI');
    expect(s().screen).toBe('import');
    expect(s().imp.step).toBe('setup');
    expect(d().importFolder.listing).not.toBeNull();
    // On the import page, Ctrl+I starts a new one.
    await press('Ctrl+KeyI');
    expect(s().imp.step).toBe('folder');
    expect(d().importFolder.listing).toBeNull();
  });

  it('while a folder is being read, ↵ says why it waits rather than skip what the read will say', () => {
    const reading = { path: '/scans/next', files: 36, read: 4 };
    const next = importNext(
      initialImport(),
      { importFolder: { reading, listing: null }, importView: null, order: [] },
      false,
    );
    expect(next).toMatchObject({ action: null, label: 'Reading…' });
    expect(next.refusal).toBe('Still reading the folder: continue once it’s read');
  });
});
