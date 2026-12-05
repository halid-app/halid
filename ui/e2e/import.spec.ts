// FR-IMP-01's Format, FR-IMP-07's name, FR-IMP-09, FR-IMP-10 and FR-DATA-08 in the browser build, on the mock picker's sample folders.
import type { Page } from '@playwright/test';
import { expect, test } from './fixtures';
import { shiftTab, tab } from './tab';

const dialog = (page: Page) => page.locator('[data-component="FolderSettingsDialog"]');
const step = (page: Page) => page.locator('[data-component="Stepper"] [aria-current="step"]');
const wayUp = (page: Page) => page.getByRole('radiogroup', { name: 'Which way up' });

/** The import's folder step on CineStill's folder: the picker's third. */
async function chooseCineStill(page: Page) {
  await page.keyboard.press('Control+KeyI');
  await page.keyboard.press('Enter');
  await expect(page.locator('[data-component="FolderContents"] [data-component="Frame"]')).toHaveCount(37);
  await page.keyboard.press('KeyF');
  await expect(page.getByText('/Users/eva/Scans/2026-10-04 portra')).toBeVisible();
  await page.keyboard.press('KeyF');
  // The question names it too: chosen with the picker, it asks at once.
  await expect(page.getByText('/Users/eva/Scans/2026-09 cinestill').first()).toBeVisible();
}

/** CineStill's roll out of the library: its folder keeps its settings. */
async function removeCineStill(page: Page) {
  await page.keyboard.press('Shift+Semicolon');
  await page.keyboard.type('remove cinestill');
  await page.keyboard.press('Enter');
  await expect(page.locator('#dlg-remove')).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(page.locator('[data-screen-label="Library"]')).toBeVisible();
  await expect(page.locator('[data-component="LibraryRollRow"]')).not.toHaveCount(0);
  await expect(page.locator('[data-component="LibraryRollRow"]', { hasText: 'CineStill' })).toHaveCount(0);
}

test('a folder imported before asks at once when chosen, and keeps its settings (FR-IMP-09)', async ({ page }) => {
  await removeCineStill(page);

  // Chosen with the picker, it asks as soon as it's read.
  await chooseCineStill(page);
  await expect(dialog(page)).toBeVisible();
  await expect(dialog(page)).toContainText('This folder was imported before');
  await expect(dialog(page)).toContainText('Frames36');
  await expect(page.locator('#dlg-import-settings')).toBeFocused();
  await expect(page.locator('#dlg-import-settings')).toHaveText('Keep its settings ↵');
  // Esc leaves everything as it was, the notice saying so; Which way up is a new scan's.
  await page.keyboard.press('Escape');
  await expect(dialog(page)).toHaveCount(0);
  await expect(step(page)).toContainText('Folder');
  await expect(page.getByText('This folder was imported before, as CineStill 400D · Sep 2026.')).toBeVisible();
  await expect(wayUp(page)).toHaveCount(0);
  // Reached with ← →, it only says so, and Continue asks.
  await page.keyboard.press('ArrowRight');
  await expect(page.getByText('/Users/eva/Scans/2026-09-22 ektar')).toBeVisible();
  await expect(wayUp(page)).toBeVisible();
  await page.keyboard.press('ArrowLeft');
  await expect(page.getByText('This folder was imported before, as CineStill 400D · Sep 2026.')).toBeVisible();
  await expect(dialog(page)).toHaveCount(0);
  await page.keyboard.press('Enter');
  await expect(dialog(page)).toBeVisible();
  // Kept: ↵ brings the roll back as it was.
  await page.keyboard.press('Enter');
  await expect(step(page)).toContainText('Import');
  await expect(page.getByRole('button', { name: /Go to roll page|Open roll/ })).toBeVisible();
  await page.keyboard.press('Enter');
  await expect(page.getByText('CineStill 400D · Sep 2026 is back, with its settings')).toBeVisible();
  await expect(page.locator('[data-screen-label="Roll page"]')).toBeVisible();
});

test('a folder already in the library asks nothing of its settings, and opens its roll page', async ({ page }) => {
  await chooseCineStill(page);
  await expect(dialog(page)).toContainText('Already in your library, as CineStill 400D · Sep 2026');
  await expect(page.locator('#dlg-import-settings')).toHaveText('Open its roll page ↵');
  await expect(dialog(page).getByRole('button', { name: /New variant from auto/ })).toHaveText(
    'New variant from auto N',
  );
  await page.keyboard.press('Enter');
  await expect(dialog(page)).toHaveCount(0);
  await expect(page.locator('[data-screen-label="Roll page"]')).toBeVisible();
});

test('started over, a folder imported before is a new one, and its settings come back from the roll page (FR-DATA-08)', async ({
  page,
}) => {
  await removeCineStill(page);
  await chooseCineStill(page);
  await expect(dialog(page)).toBeVisible();
  // S starts over: back on the folder step, told before the import starts, and asked which way up.
  await page.keyboard.press('KeyS');
  await expect(dialog(page)).toHaveCount(0);
  await expect(step(page)).toContainText('Folder');
  await expect(page.getByText('this folder’s settings are moved aside to .halid.previous')).toBeVisible();
  await expect(wayUp(page)).toBeVisible();
  await page.keyboard.press('KeyT');
  await expect(wayUp(page).getByRole('radio', { checked: true })).toContainText('Upside down');
  await page.keyboard.press('KeyT');
  // Answered once: ↵ imports it, as a repeat roll does from this step (FR-IMP-11).
  await page.keyboard.press('Enter');
  await expect(dialog(page)).toHaveCount(0);
  await expect(page.getByRole('button', { name: /Open roll/ })).toBeVisible();
  // The new roll, in Edit; up to its roll page.
  await page.keyboard.press('Enter');
  await expect(page.locator('[data-screen-label="Edit frame"], [data-screen-label="Review"]').first()).toBeVisible();
  await page.keyboard.press('Control+BracketLeft');
  await expect(page.locator('[data-screen-label="Roll page"]')).toBeVisible();
  await expect(page.locator('[data-component="EarlierSettings"]')).toContainText('Bring back settings from');
  await page.keyboard.press('Shift+Semicolon');
  await page.keyboard.type('bring back');
  await page.keyboard.press('Enter');
  const bringBack = page.locator('[data-component="BringBackDialog"]');
  await expect(bringBack).toContainText('Bring back Scan 1’s earlier settings?');
  await expect(page.locator('#dlg-bring-back')).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(bringBack).toHaveCount(0);
  await expect(page.locator('[data-screen-label="Roll page"]')).toContainText('CineStill 400D · Sep 2026');
  await expect(page.getByText('The earlier settings are back')).toBeVisible();
});

test('a roll scanned at different exposures says so on the folder step, and imports (FR-IMP-10)', async ({ page }) => {
  const notice = page.locator('[data-component="Notice"]', { hasText: 'EXPOSURE' });
  await page.keyboard.press('Control+KeyI');
  await page.keyboard.press('Enter');
  await expect(page.locator('[data-component="FolderContents"] [data-component="Frame"]')).toHaveCount(37);
  // Ektar's frames share one exposure; its flat-field's own is left out.
  await expect(notice).toHaveCount(0);
  await page.keyboard.press('KeyF');
  await expect(page.getByText('/Users/eva/Scans/2026-10-04 portra')).toBeVisible();
  await expect(notice).toContainText('This roll was scanned at different exposures, 1/500–1/200 s at f/5.6');
  await expect(notice).toContainText('scan in manual exposure, every frame at the same settings.');
  // A warning, not a block: imported, from the folder step as a repeat roll is (FR-IMP-11).
  await page.keyboard.press('Enter');
  await expect(page.getByRole('button', { name: /Open roll/ })).toBeVisible();
});

test('the metadata step’s Format is one Tab stop, and the arrows move it (FR-IMP-01)', async ({ page }) => {
  await page.keyboard.press('Control+KeyI');
  await page.keyboard.press('Enter');
  await expect(page.locator('[data-component="FolderContents"] [data-component="Frame"]')).not.toHaveCount(0);
  await page.keyboard.press('KeyU');
  await page.keyboard.press('Backspace');
  await expect(step(page)).toContainText('Metadata');
  const format = page.locator('[data-choice="format"]');
  const pressed = format.locator('[aria-pressed="true"]');
  await format.focus();
  const was = await pressed.textContent();
  await page.keyboard.press('ArrowRight');
  await expect(pressed).not.toHaveText(was!);
  await tab(page);
  expect(await page.evaluate(() => document.activeElement?.closest('[data-choice="format"]'))).toBeNull();
  await expect(page.locator('input:focus')).toHaveCount(1);
});

test('a roll named at import has that name in the library (FR-IMP-07)', async ({ page }) => {
  await page.keyboard.press('Control+KeyI');
  await page.keyboard.press('Enter');
  await expect(page.locator('[data-component="FolderContents"] [data-component="Frame"]')).toHaveCount(37);
  const name = page.getByRole('textbox', { name: 'Name', exact: true });
  await expect(name).toHaveAttribute('placeholder', 'Roll');
  // A Tab stop, before the film stock's.
  await page.getByPlaceholder('Search film stocks…').focus();
  await shiftTab(page);
  await expect(name).toBeFocused();
  await page.keyboard.type('Dunes at dusk');
  await expect(page.locator('[data-part="import-summary"]')).toContainText('new roll “Dunes at dusk”');
  // Esc leaves the field and nothing else.
  await page.keyboard.press('Escape');
  await expect(name).not.toBeFocused();
  await expect(step(page)).toContainText('Folder');
  await name.focus();
  await page.keyboard.press('Enter');
  await expect(page.getByRole('button', { name: /Open roll/ })).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.locator('[data-component="LibraryRollRow"]', { hasText: 'Dunes at dusk' })).toHaveCount(1);
});
