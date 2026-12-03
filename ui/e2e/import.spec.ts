// FR-IMP-01's Format, FR-IMP-09, FR-IMP-10 and FR-DATA-08 in the browser build, on the mock picker's sample folders.
import type { Page } from '@playwright/test';
import { expect, test } from './fixtures';
import { tab } from './tab';

const dialog = (page: Page) => page.locator('[data-component="FolderSettingsDialog"]');
const step = (page: Page) => page.locator('[data-component="Stepper"] [aria-current="step"]');

/** The import's folder step on CineStill's folder: the picker's third. */
async function chooseCineStill(page: Page) {
  await page.keyboard.press('Control+KeyI');
  await page.keyboard.press('Enter');
  await expect(page.locator('[data-component="FolderContents"] [data-component="Frame"]')).toHaveCount(37);
  await page.keyboard.press('KeyF');
  await expect(page.getByText('/Users/eva/Scans/2026-10-04 portra')).toBeVisible();
  await page.keyboard.press('KeyF');
  await expect(page.getByText('/Users/eva/Scans/2026-09 cinestill')).toBeVisible();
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

test('a folder imported before asks whether to keep its settings or start over (FR-IMP-09)', async ({ page }) => {
  await removeCineStill(page);

  await chooseCineStill(page);
  await expect(page.getByText('This folder was imported before, as CineStill 400D · Sep 2026.')).toBeVisible();
  await expect(dialog(page)).toHaveCount(0);
  // Continue asks; Esc leaves everything as it was.
  await page.keyboard.press('Enter');
  await expect(dialog(page)).toBeVisible();
  await expect(dialog(page)).toContainText('This folder was imported before');
  await expect(dialog(page)).toContainText('Frames36');
  await expect(page.locator('#dlg-import-settings')).toBeFocused();
  await expect(page.locator('#dlg-import-settings')).toHaveText('Keep its settings ↵');
  await page.keyboard.press('Escape');
  await expect(dialog(page)).toHaveCount(0);
  await expect(step(page)).toContainText('Folder');
  // S starts over: on through the steps, told before the import starts.
  await page.keyboard.press('Enter');
  await page.keyboard.press('KeyS');
  await expect(dialog(page)).toHaveCount(0);
  await expect(step(page)).toContainText('Roll');
  await page.keyboard.press('Enter');
  await page.keyboard.press('Enter');
  await expect(step(page)).toContainText('Scan setup');
  await expect(page.getByText('this folder’s settings are moved aside to .halid.previous')).toBeVisible();
  // Back to the folder, and kept instead: ↵ brings the roll back as it was.
  await page.keyboard.press('Backspace');
  await page.keyboard.press('Backspace');
  await page.keyboard.press('Backspace');
  await expect(step(page)).toContainText('Folder');
  await page.keyboard.press('Enter');
  await page.keyboard.press('Enter');
  await expect(step(page)).toContainText('Import');
  await expect(page.getByRole('button', { name: /Go to roll page|Open roll/ })).toBeVisible();
  await page.keyboard.press('Enter');
  await expect(page.getByText('CineStill 400D · Sep 2026 is back, with its settings')).toBeVisible();
  await expect(page.locator('[data-screen-label="Roll page"]')).toBeVisible();
});

test('a folder already in the library asks nothing of its settings, and opens its roll page', async ({ page }) => {
  await chooseCineStill(page);
  await expect(page.getByText('This folder is already in your library, as CineStill 400D · Sep 2026.')).toBeVisible();
  await page.keyboard.press('Enter');
  await expect(dialog(page)).toContainText('Already in your library, as CineStill 400D · Sep 2026');
  await expect(page.locator('#dlg-import-settings')).toHaveText('Open its roll page ↵');
  await expect(dialog(page).getByRole('button', { name: /New variant from auto/ })).toHaveText(
    'New variant from auto N',
  );
  await page.keyboard.press('Enter');
  await expect(dialog(page)).toHaveCount(0);
  await expect(page.locator('[data-screen-label="Roll page"]')).toBeVisible();
});

test('settings set aside by starting over come back from the roll page (FR-DATA-08)', async ({ page }) => {
  await removeCineStill(page);
  await chooseCineStill(page);
  await page.keyboard.press('Enter');
  await page.keyboard.press('KeyS');
  await page.keyboard.press('Enter');
  await page.keyboard.press('Enter');
  await expect(step(page)).toContainText('Scan setup');
  await page.keyboard.press('Enter');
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
