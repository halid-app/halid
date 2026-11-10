// FR-IMP-09 in the browser build: importing a folder Halid has worked on
// before asks what to do with its settings, before anything changes, and
// answers from the keyboard. The mock's folder picker offers its two sample
// folders, then CineStill's, which has its settings.
import { expect, test, type Page } from '@playwright/test';

let errors: string[] = [];

test.beforeEach(async ({ page }) => {
  errors = [];
  page.on('pageerror', (e) => errors.push(e.message));
  page.on('console', (m) => {
    // The mock's stock photos come over the network (picsum.photos): one that
    // fails to load is the network's error, not the app's.
    if (m.type() === 'error' && !m.location().url.startsWith('https://picsum.photos/')) errors.push(m.text());
  });
  await page.goto('/');
  await expect(page.getByText('CineStill 400D · Sep 2026').first()).toBeVisible();
});

test.afterEach(() => expect(errors).toEqual([]));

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

test('a folder imported before asks whether to keep its settings or start over (FR-IMP-09)', async ({ page }) => {
  // Its roll out of the library: the folder keeps its settings.
  await page.keyboard.press('Shift+Semicolon');
  await page.keyboard.type('remove cinestill');
  await page.keyboard.press('Enter');
  await expect(page.locator('#dlg-remove')).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(page.locator('[data-screen-label="Library"]')).toBeVisible();
  await expect(page.locator('[data-component="LibraryRollRow"]')).not.toHaveCount(0);
  await expect(page.locator('[data-component="LibraryRollRow"]', { hasText: 'CineStill' })).toHaveCount(0);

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
  await expect(dialog(page).getByRole('button', { name: /New variant from auto/ })).toHaveText('New variant from auto N');
  await page.keyboard.press('Enter');
  await expect(dialog(page)).toHaveCount(0);
  await expect(page.locator('[data-screen-label="Roll page"]')).toBeVisible();
});
