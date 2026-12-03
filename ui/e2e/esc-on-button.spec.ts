// Esc works from the inside out (SPEC §7.4): on a button reached by keyboard, it lets go of the button first.
import { expect, test } from './fixtures';

test('Esc on a focused button drops the focus; a second Esc goes back', async ({ page }) => {
  await page.keyboard.press('o');
  await page.keyboard.press('z');
  const accept = page.locator('[data-component="SidebarFrame"]').getByRole('button', { name: /Accept/ });
  // Focus moved after a key shows as the keyboard's (:focus-visible), as Tab's does.
  await accept.focus();
  await expect(accept).toBeFocused();
  await page.keyboard.press('Escape');
  await expect(page.locator('body')).toBeFocused();
  await expect(page.locator('[data-screen-label="Edit frame"]')).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.locator('[data-component="ReviewBar"]')).toBeVisible();
});
