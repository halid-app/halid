// SPEC §12, keyboard end-to-end: work a roll in the real UI using only keys.
import type { Page } from '@playwright/test';
import { expect, LIBRARY, test } from './fixtures';
import { tab } from './tab';

const header = (page: Page) => page.locator('[data-component="ScanHeader"]');
/** The queue's key as the page writes it: ⌘ when its user agent says Mac (FR-KEY-03), as Playwright's WebKit's does on Linux too. */
const queueKey = async (page: Page) => ((await page.evaluate(() => /Mac/.test(navigator.userAgent))) ? '⌘J' : 'Ctrl J');
const bar = (page: Page) => page.locator('[data-component="ReviewBar"]');
/** The header's progress: its Accepted and Skipped readouts. */
const progress = (page: Page) => header(page).locator('[data-part="accepted"], [data-part="skipped"]');

test('correct and accept a whole roll from the keyboard, then export', async ({ page }) => {
  // Library → scanning at the first open frame.
  await page.keyboard.press('o');
  await expect(progress(page)).toHaveText(['Accepted14/35', 'Skipped1']);
  await expect(bar(page)).toContainText('CORRECTED');

  // Edit the active frame: +D twice, −M once (by physical key position).
  await page.keyboard.press('z');
  await expect(page.locator('[data-component="EditSidebar"]')).toBeVisible();
  await page.keyboard.press('KeyW');
  await page.keyboard.press('KeyW');
  await page.keyboard.press('KeyK');
  await expect(page.locator('[data-component="StepReadoutLarge"]')).toContainText('+4');
  await expect(page.locator('[data-component="StepReadoutLarge"]')).toContainText('−2');

  // In Edit, accepting moves on to the next frame (FR-LAB-06).
  await page.keyboard.press('Enter');
  await expect(progress(page)).toHaveText(['Accepted15/35', 'Skipped1']);
  await expect(page.locator('[data-component="SidebarFrame"]')).toContainText('FRAME17');
  for (let i = 0; i < 20; i++) await page.keyboard.press('Enter');
  await expect(progress(page)).toHaveText(['Accepted35', 'Skipped1']);

  // Back to Review: the export button turns into the orange "Export 35".
  await page.keyboard.press('z');
  const exportButton = bar(page).getByRole('button', { name: /Export 35/ });
  await expect(exportButton).toBeVisible();

  // Ctrl E, then ↵ exports.
  await page.keyboard.press('Control+KeyE');
  await expect(page.getByText("The 35 frames that aren't skipped are all accepted.")).toBeVisible();
  await expect(page.locator('#dlg-export')).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(page.locator('[data-component="StatusLine"]')).toHaveText(
    `Exporting 35 frames → …/2026-09 cinestill/export · keep working · ${await queueKey(page)} shows progress`,
  );
  // It runs in the background (§10.6); the sample disk is full at frame 22.
  await expect(page.locator('[data-component="ExportIndicator"]')).toContainText('EXPORTING');
  await expect(page.locator('[data-component="ExportToast"]')).toContainText(
    '34 of 35 exported · 1 failed → …/2026-09 cinestill/export',
    { timeout: 10_000 },
  );
});

test('Esc goes back through the pages visited, closing a dialog first', async ({ page }) => {
  await page.keyboard.press('j'); // Portra: its scan has two variants
  await page.keyboard.press('Enter'); // roll page
  await expect(page.locator('[data-screen-label="Roll page"]')).toBeVisible();
  await page.keyboard.press('Enter'); // scanning
  await expect(header(page)).toBeVisible();
  await page.keyboard.press('Shift+Slash'); // ?
  await expect(page.locator('[data-component="ShortcutSheet"]')).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.locator('[data-component="ShortcutSheet"]')).toHaveCount(0);
  await page.keyboard.press('Escape');
  await expect(page.locator('[data-screen-label="Roll page"]')).toBeVisible();

  // Delete-variant dialog: focus on the main button.
  await page.keyboard.press('Backspace');
  await expect(page.locator('#dlg-delvar')).toBeFocused();
  await page.keyboard.press('Escape');
  await page.keyboard.press('Escape');
  await expect(page.locator('[data-screen-label="Library"]')).toBeVisible();
});

test('in the library, the focused roll is the selected one: Tab to a roll, then j and k move both', async ({
  page,
}) => {
  const focused = () =>
    page.evaluate(() => document.activeElement?.closest('[data-roll-row]')?.getAttribute('data-roll-row') ?? null);
  const selected = page.locator('[data-roll-row][aria-current="true"]');
  await expect(selected).toHaveAttribute('data-roll-row', '0');
  for (let i = 0; i < 30 && (await focused()) !== '1'; i++) await tab(page);
  expect(await focused()).toBe('1');
  await expect(selected).toHaveAttribute('data-roll-row', '1');
  await page.keyboard.press('j');
  await expect(selected).toHaveAttribute('data-roll-row', '2');
  expect(await focused()).toBe('2');
  await page.keyboard.press('k');
  await page.keyboard.press('k');
  await expect(selected).toHaveAttribute('data-roll-row', '0');
  expect(await focused()).toBe('0');
});

test('Tab goes round a dialog’s buttons, both ways, and stays inside', async ({ page, browserName }) => {
  test.skip(
    browserName === 'webkit',
    'Radix’s focus trap ignores ⌥Tab, the Tab that reaches buttons here (e2e/tab.ts)',
  );
  await page.keyboard.press('j');
  await page.keyboard.press('Enter'); // roll page
  await page.keyboard.press('Backspace'); // Delete variant: Cancel, then the main button
  const main = page.locator('#dlg-delvar');
  const cancel = page.getByRole('dialog').getByRole('button', { name: /Cancel/ });
  await expect(main).toBeFocused();
  await tab(page);
  await expect(cancel).toBeFocused();
  await tab(page);
  await expect(main).toBeFocused();
  await page.keyboard.press('Shift+Tab');
  await expect(cancel).toBeFocused();
});

test('an input method keeps the ↵ that confirms a word: a variant renamed in Japanese (FR-KEY-05)', async ({
  page,
  browserName,
}) => {
  // Only Chromium's DevTools protocol composes text. dispatcher.test.ts covers WebKit's ↵.
  test.skip(browserName !== 'chromium', 'no input method to drive in WebKit');
  await page.keyboard.press('j'); // Portra
  await page.keyboard.press('Enter'); // roll page
  await page.keyboard.press('r');
  const field = page.locator('[data-component="InlineRename"]');
  await expect(field).toBeFocused();
  const cdp = await page.context().newCDPSession(page);
  await cdp.send('Input.imeSetComposition', { text: 'にほん', selectionStart: 3, selectionEnd: 3 });
  await page.keyboard.press('Enter'); // composing: the input method's
  await cdp.send('Input.insertText', { text: '日本' });
  await expect(field).toHaveValue('日本');
  await page.keyboard.press('Enter');
  await expect(field).toHaveCount(0);
  await expect(page.locator('[data-component="StatusLine"]')).toHaveText('Renamed “neutral” to “日本”');
});

test('import: the scan setup step shows the flat-field’s picture, and follows the pick (FR-IMP-06)', async ({
  page,
}) => {
  await page.keyboard.press('Control+KeyI');
  await page.keyboard.press('Enter'); // choose folder: one with a flat-field among its files
  await expect(page.locator('[data-component="FolderContents"]').getByText('FLAT-FIELD')).toBeVisible();
  // A repeat roll: its setup's step is U from the folder step (FR-IMP-11).
  await page.keyboard.press('KeyU');
  const picture = page.locator('[data-component="FlatFieldPicture"]');
  const img = picture.getByRole('img');
  await expect(img).toHaveAccessibleName('The flat-field DSC_0001.NEF');
  await expect(picture).toHaveAttribute('data-state', 'shown');
  // Another file: none until it's picked, then its own picture, portrait as its check says.
  await page.keyboard.press('KeyJ');
  await expect(picture).toHaveText('No flat-field');
  await page.keyboard.press('Enter');
  await expect(img).toHaveAccessibleName('The flat-field flat_2026-10-02.NEF');
  await expect(picture).toHaveAttribute('data-state', 'shown');
  expect(await img.evaluate((i: HTMLImageElement) => i.naturalWidth < i.naturalHeight)).toBe(true);
  await expect(page.locator('[data-component="Notice"]')).toContainText('the flat is portrait');
  // No flat-field: no picture.
  await page.keyboard.press('KeyJ');
  await expect(img).toHaveCount(0);
  await expect(picture).toHaveText('No flat-field');
});

test('import: the folder step shows what a folder holds, and F chooses another (FR-IMP-01)', async ({ page }) => {
  await page.keyboard.press('Control+KeyI');
  await page.keyboard.press('Enter'); // choose folder
  const files = page.locator('[data-component="FolderContents"] [data-component="Frame"]');
  await expect(files).toHaveCount(37);
  await expect(files.first()).toHaveAttribute('title', 'DSC_0001.NEF');
  await expect(page.locator('[data-component="FolderContents"]').getByText('FLAT-FIELD')).toBeVisible();
  // Not the roll: another folder, its files instead.
  await page.keyboard.press('KeyF');
  await expect(page.getByText('/Users/eva/Scans/2026-10-04 portra')).toBeVisible();
  await expect(files).toHaveCount(24);
  // A repeat roll starts from here (FR-IMP-11).
  await expect(page.getByRole('button', { name: /Start import/ })).toBeVisible();
});

test('import: ← and → step through the folders beside it, each one’s frames showing (FR-IMP-01)', async ({ page }) => {
  await page.keyboard.press('Control+KeyI');
  await page.keyboard.press('Enter'); // choose folder
  const beside = page.locator('[data-component="BesideFolders"]');
  const files = page.locator('[data-component="FolderContents"] [data-component="Frame"]');
  await expect(beside).toContainText('5 of 6 in Scans');
  await page.keyboard.press('ArrowRight');
  await expect(page.getByText('/Users/eva/Scans/2026-10-04 portra')).toBeVisible();
  await expect(files).toHaveCount(24);
  await page.keyboard.press('ArrowLeft');
  await page.keyboard.press('ArrowLeft');
  await expect(beside).toContainText('4 of 6 in Scans');
  await expect(page.getByText('IN YOUR LIBRARY', { exact: true })).toBeVisible();
});

test.describe(() => {
  // Its files take a while to read, as a large roll's do in the app.
  test.use({ start: { ...LIBRARY, url: '/?glanceMs=60' } });

  test('import: a folder being read says so, and how far it has got (#339)', async ({ page }) => {
    await page.keyboard.press('Control+KeyI');
    await page.keyboard.press('Enter'); // choose folder
    const reading = page.locator('[data-component="FolderReading"]');
    const files = page.locator('[data-component="FolderContents"] [data-component="Frame"]');
    await expect(reading).toHaveText(/^Reading \d+ of 37 RAW files$/);
    await expect(page.getByText('/Users/eva/Scans/2026-09-22 ektar')).toBeVisible();
    await expect(page.getByRole('button', { name: 'Reading…' })).toBeVisible();
    await expect(files).toHaveCount(0);
    await expect(reading).toHaveText(/^Reading [1-9]\d* of 37 RAW files$/);
    await expect(files).toHaveCount(37);
    await expect(reading).toHaveCount(0);
    await expect(page.getByRole('button', { name: /Start import/ })).toBeVisible();
  });
});

test('with the filters open, Tab goes into them before the rolls (FR-KEY-10)', async ({ page }) => {
  await page.keyboard.press('KeyF');
  await tab(page);
  await expect(page.locator('[data-component="FilterBar"]').getByRole('combobox', { name: 'Process' })).toBeFocused();
});

test('with a filter on, Tab goes to Clear first (FR-KEY-10)', async ({ page }) => {
  await page.keyboard.press('Shift+Semicolon');
  await page.keyboard.type('filter b&w');
  await page.keyboard.press('Enter');
  const clear = page.locator('[data-component="FilterBar"]').getByRole('button', { name: 'Clear' });
  await expect(clear).toHaveText('Clear1');
  await expect(page.locator('[data-component="CommandPalette"]')).toHaveCount(0);
  await tab(page);
  await expect(clear).toBeFocused();
});

test('command palette runs a filter', async ({ page }) => {
  await page.keyboard.press('Shift+Semicolon');
  await page.keyboard.type('filter b&w');
  await page.keyboard.press('Enter');
  await expect(page.locator('[data-component="LibraryRollRow"]')).toHaveCount(3);
  await expect(page.locator('[data-component="FilterBar"]').getByRole('button', { name: 'Clear' })).toHaveText(
    'Clear1',
  );
});

test('at 960×500 the palette stays above the key-hint line, its chosen row in sight (#586)', async ({ page }) => {
  await page.setViewportSize({ width: 960, height: 500 });
  await page.keyboard.press('Shift+Semicolon');
  const palette = page.locator('[data-component="CommandPalette"]');
  for (let i = 0; i < 14; i++) await page.keyboard.press('Control+KeyJ');
  await expect(palette.getByRole('option', { selected: true })).toBeInViewport({ ratio: 1 });
  const [box, line] = await Promise.all([
    palette.boundingBox(),
    page.locator('[data-component="KeyHintLine"]').boundingBox(),
  ]);
  expect(box!.y + box!.height).toBeLessThanOrEqual(line!.y);
});

test('a key changed in Keys works at once, and the sheet shows it (FR-KEY-06)', async ({ page }) => {
  await page.keyboard.press('Shift+Semicolon');
  await page.keyboard.type('change keys');
  await page.keyboard.press('Enter');
  const keys = page.locator('[data-component="KeymapDialog"]');
  await expect(keys).toBeVisible();
  await page.keyboard.press('Slash');
  await expect(page.locator('#keymap-search')).toBeFocused();
  await page.keyboard.type('crop mode');
  await page.keyboard.press('Enter');
  await expect(keys.locator('[data-part="capturing"]')).toBeVisible();
  // A key that's taken is refused, and says what has it.
  await page.keyboard.press('KeyW');
  await expect(keys.locator('[data-part="refused"]')).toHaveText(/^W is taken: .+ \(Edit\)$/);
  await page.keyboard.press('Enter');
  await page.keyboard.press('Shift+KeyG');
  await expect(keys.locator('[data-component="KeyRow"][aria-current="true"]')).toContainText('was');
  await page.keyboard.press('Escape');
  await page.keyboard.press('Escape');
  await expect(keys).toBeHidden();

  await page.keyboard.press('o');
  await page.keyboard.press('z');
  await expect(page.locator('[data-component="EditSidebar"]')).toBeVisible();
  await page.keyboard.press('KeyC');
  await expect(page.locator('[data-component="ModeBar"]')).toBeHidden();
  await page.keyboard.press('Shift+KeyG');
  await expect(page.locator('[data-component="ModeBar"]')).toBeVisible();
  await page.keyboard.press('Escape');
  await page.keyboard.press('Shift+Slash');
  await expect(
    page.locator('[data-component="ShortcutSheet"] [data-group] > div').filter({ hasText: /^⇧GCrop mode$/ }),
  ).toHaveCount(1);
});

test('a new key preset keeps the focus on Key preset, the sheet where it was (#631)', async ({ page }) => {
  await page.keyboard.press('Control+Comma');
  const preset = page.locator('[data-ctl="keyPreset"]');
  await preset.focus();
  await page.keyboard.press('ArrowUp');
  await expect(preset).toContainText('Numpad');
  await expect(preset.locator('[aria-pressed="true"]')).toHaveText('Numpad');
  await expect(preset).toBeFocused();
  // ↑ again stops at the last choice: the theme stays as it was.
  const theme = await page.locator('[data-ctl="theme"] [aria-pressed="true"]').textContent();
  await page.keyboard.press('ArrowUp');
  await expect(page.locator('[data-ctl="theme"] [aria-pressed="true"]')).toHaveText(theme!);
});

test('date picker: keys move the cursor, picking the start moves to the end', async ({ page }) => {
  await page.keyboard.press('j');
  await page.keyboard.press('Enter'); // Portra roll page
  await page.locator('#roll-from').click();
  const picker = page.locator('[data-component="DatePicker"]');
  await expect(picker).toContainText('August 2026');
  await expect(picker).toContainText('PICK START DATE');
  await page.keyboard.press('ArrowRight');
  await page.keyboard.press('Enter');
  await expect(page.locator('#roll-from')).toHaveValue('13 Aug 2026');
  await expect(page.locator('#roll-to')).toBeFocused();
  await expect(picker).toContainText('PICK END DATE · FROM 13 AUG 2026');
});

test('date picker: only the month shown has days, and the keys go on into the next (#599)', async ({ page }) => {
  await page.keyboard.press('j');
  await page.keyboard.press('Enter'); // Portra roll page, shot from 12 Aug 2026
  await page.locator('#roll-from').click();
  const picker = page.locator('[data-component="DatePicker"]');
  const days = picker.getByRole('button', { name: /^\d+$/ });
  await expect(picker).toContainText('August 2026');
  await expect(days).toHaveCount(31);
  await expect(days.first()).toHaveText('1');
  // Three weeks on: 2 Sep.
  for (let i = 0; i < 3; i++) await page.keyboard.press('ArrowDown');
  await expect(picker).toContainText('September 2026');
  await expect(days).toHaveCount(30);
  await page.keyboard.press('Enter');
  await expect(page.locator('#roll-from')).toHaveValue('2 Sep 2026');
});

test('exposure: Overview edge print and captions, and the live Edit readout', async ({ page }) => {
  await page.keyboard.press('o'); // CineStill frame 16: CORRECTED D+2 M−1, balanced at −0.3 EV
  const active = page.locator('[data-component="FrameCaption"]').filter({ hasText: 'CORRECTED' });
  await expect(active).toHaveAttribute('title', 'Frame 16 · CORRECTED · Balanced · −0.3 EV');
  await expect(active.locator('[data-component="MeterMark"]')).toHaveText('−0.3 EV');
  await expect(
    page.locator('[data-component="EdgePrint"] [data-component="StepReadout"]', { hasText: 'D+2 M−1' }),
  ).toBeVisible();

  // Strip layout: the caption carries the corrections too.
  await page.keyboard.press('v');
  await expect(active).toContainText('D+2 M−1');
  await expect(active).toHaveAttribute('title', 'Frame 16 · CORRECTED · Balanced · −0.3 EV · D+2 M−1');

  // Edit: the readout follows the corrections. ×4 darker tips it into "Looks dark", and the line under it names the key back.
  await page.keyboard.press('z');
  const readout = page.locator('[data-component="ExposureReadout"]');
  const hint = page.locator('[data-component="ExposureHint"]');
  await expect(readout).toContainText('EV−0.3Balanced');
  await expect(hint).toHaveText('No clipping');
  await page.keyboard.press('Shift+KeyW');
  await expect(readout).toContainText('Looks dark');
  await expect(hint).toHaveText('Try S (lighter)');
});

test('a step’s undo is Edit’s: in Review, Ctrl Z, ⌫ and = change nothing and say to press Z (FR-LAB-20)', async ({
  page,
}) => {
  await page.keyboard.press('o'); // CineStill frame 16: CORRECTED D+2 M−1
  const corrections = (text: string) =>
    page.locator('[data-component="EdgePrint"] [data-component="StepReadout"]', { hasText: text });
  const large = page.locator('[data-component="StepReadoutLarge"]');
  const status = page.locator('[data-component="StatusLine"]');

  // A change in Edit: D+3.
  await page.keyboard.press('z');
  await page.keyboard.press('KeyW');
  await expect(large).toContainText('+3');

  // Review: none of them undoes it, resets the frame or copies the previous one's steps.
  await page.keyboard.press('z');
  await expect(corrections('D+3 M−1')).toBeVisible();
  await page.keyboard.press('Control+KeyZ');
  await expect(status).toHaveText('Review undoes only accepts and skips — press Z to undo in Edit');
  for (const key of ['Backspace', 'Equal']) await page.keyboard.press(key);
  await expect(status).toHaveText('Review — press Z to edit frame 16');
  await expect(corrections('D+3 M−1')).toBeVisible();

  // Edit: the same key undoes.
  await page.keyboard.press('z');
  await expect(large).toContainText('+3');
  await page.keyboard.press('Control+KeyZ');
  await expect(large).not.toContainText('+3');
  await expect(large).toContainText('+2');
  await expect(status).toHaveText('Undid D+1 on frame 16');
});

test('Ctrl Z right after Enter takes back that accept, on the frame it was made on (FR-LAB-11)', async ({ page }) => {
  await page.keyboard.press('o'); // CineStill frame 16: CORRECTED
  const status = page.locator('[data-component="StatusLine"]');
  await page.keyboard.press('z');
  await page.keyboard.press('Enter');
  await expect(page.locator('[data-component="SidebarFrame"]')).toContainText('FRAME17');
  await page.keyboard.press('Control+KeyZ');
  await expect(status).toHaveText('Undid accept on frame 16');
  await expect(page.locator('[data-component="SidebarFrame"]')).toContainText('FRAME16');
});

test('closing a dialog gives focus back to where it was; one opened in its place keeps its own (§7.4)', async ({
  page,
}) => {
  // Export from Review's Export button: Esc, and the button has focus again.
  await page.keyboard.press('o');
  const exportButton = bar(page).getByRole('button', { name: /Export/ });
  await exportButton.focus();
  await page.keyboard.press('Control+KeyE');
  await expect(page.locator('#dlg-export')).toBeFocused();
  await page.keyboard.press('Escape');
  await expect(exportButton).toBeFocused();

  // Preferences, then Keys in its place: Keys keeps its list, and focus comes back only once both have closed.
  await page.keyboard.press('Control+BracketLeft');
  await page.keyboard.press('Control+BracketLeft');
  const roll = page.getByRole('button', { name: 'CineStill 400D · Sep 2026' });
  await roll.focus();
  await page.keyboard.press('Control+Comma');
  await page.getByRole('button', { name: 'Change keys…' }).click();
  await expect(page.locator('#dlg-keymap')).toBeFocused();
  await page.keyboard.press('Escape');
  await expect(page.locator('[data-component="PreferencesSheet"] [data-ctl]').first()).toBeFocused();
  await page.keyboard.press('Escape');
  await expect(roll).toBeFocused();
});
