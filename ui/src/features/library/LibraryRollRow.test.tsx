// What the library shows of each roll (FR-LIB-01, -11): its pick as
// thumbnails, its name, stock, format, shot dates, scans and progress, on
// the rendered app and the mock backend.
import { render } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { App } from '../../App';
import { settle } from '../../test/edit';

const row = (name: string) =>
  [...document.querySelectorAll('[data-component="LibraryRollRow"]')].find((r) => r.textContent?.includes(name))!;

describe('a roll in the library', () => {
  it('shows its pick as thumbnails, with its details and progress', async () => {
    render(<App />);
    await settle();
    const cs = row('CineStill 400D · Sep 2026');
    // The stock is in the name: the details don't say it again.
    expect(cs.textContent).toContain('CineStill 400D · Sep 202635mm · 5–9 Sep 2026 · 1 scan');
    expect(cs.textContent).toContain('14/36 accepted');
    expect(cs.querySelectorAll('[data-component="Frame"]')).toHaveLength(36);
    // Offline: its cached thumbnails, and Locate….
    const tx = row('Tri-X · Jun 2026');
    expect(tx.textContent).toContain('OFFLINE');
    expect(tx.textContent).toContain('drive not connected · cached thumbnails');
    expect(tx.querySelectorAll('[data-component="Frame"]')).toHaveLength(36);
  });
});
