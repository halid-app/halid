// Deleting a variant and removing a scan on the rendered app and the mock:
// each asks first, and when what goes holds the roll's pick, says where
// the pick moves, as the core moves it (FR-VER-03).
import { render } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { App } from '../../App';
import { d, press, s, settle } from '../../test/edit';

const dialog = () => document.querySelector('[data-component="Dialog"]')?.textContent ?? '';

/** Portra's roll page, with a row of its selected. */
async function rollPage(row: { scan: string; variant: string }) {
  s().openRoll('pt');
  render(<App />);
  await settle();
  s().setRowSel(row);
  await settle();
}

describe('the roll page asks before a variant or scan goes', () => {
  it('deleting the pick says it moves to the variant before it, or the second', async () => {
    const pick = d().rolls.pt.pick!;
    await rollPage(pick);
    await s().askDelVar();
    await settle();
    expect(s().overlay).toBe('delVar');
    expect(dialog()).toContain("It's the roll's pick — “warm” becomes the pick.");
    // Asking changed nothing.
    expect(d().rolls.pt.pick).toEqual(pick);
    await press('Enter');
    expect(s().overlay).toBeNull();
    expect(d().rolls.pt.pick?.variant).toBe('v-warm');
  });

  it('deleting another variant says nothing of the pick', async () => {
    await rollPage({ scan: 'pt-2', variant: 'v-warm' });
    await s().askDelVar();
    await settle();
    expect(s().overlay).toBe('delVar');
    expect(dialog()).not.toContain('becomes the pick');
  });

  it('removing the scan with the pick says which scan’s variant takes it', async () => {
    await rollPage(d().rolls.pt.pick!);
    await s().askRemoveScan();
    await settle();
    expect(s().overlay).toBe('removeScan');
    expect(dialog()).toContain('It holds the pick — Scan 1 · default becomes the pick.');
    await press('Escape');
    expect(d().rolls.pt.scans).toHaveLength(2);
  });
});
