// A scan opened after its setup was edited asks whether to use it
// (FR-LENS-02): on the rendered app and the mock backend (the real core,
// as WebAssembly).
import { describe, expect, it } from 'vitest';
import { backend } from '../../backend';
import type { SetupPatch } from '../../backend/contract.gen';
import { d, openEdit, press, s, settle } from '../../test/edit';

const dialog = () => document.querySelector('[data-component="NewerSetupDialog"]')?.textContent ?? null;
/** Whether frames 1 to 3 show flipped. */
const shown = () => [0, 1, 2].map((i) => d().frames[d().open!.frameIds[i]].layout!.turn.flip);

/** CineStill's setup, Copy stand · Valoi, edited. */
async function edit(patch: SetupPatch) {
  await backend().call({ type: 'updateSetup', setup: 'valoi', patch });
  await settle();
}

/** CineStill opened again, from its roll page. */
async function reopen() {
  s().openRoll('cs');
  await s().openScan('cs');
  await settle();
}

describe('a scan whose setup was edited since', () => {
  it('asks as it opens; ↵ uses the setup as it is now, and it asks nothing more', async () => {
    await openEdit();
    await edit({ mirrored: true });
    await reopen();
    expect(s().overlay).toBe('newerSetup');
    expect(dialog()).toContain('“Copy stand · Valoi” has changed since this scan was made');
    expect(dialog()).toContain(
      'Now mirrored: the film faced the camera emulsion side, so every frame is flipped back.',
    );
    expect(dialog()).toContain('frames you flipped by hand stay as they are');
    expect(shown()).toEqual([false, false, false]);
    await press('Enter');
    expect(s().toastMsg).toBe('This scan now uses “Copy stand · Valoi” as it is — rendering 36 frames × 1 variant');
    expect(shown()).toEqual([true, true, true]);
    await reopen();
    expect(s().overlay).toBeNull();
  });

  it('Esc asks again next time, K keeps the scan’s own until the next edit, and another variant isn’t asked', async () => {
    await openEdit();
    await edit({ mirrored: true });
    await reopen();
    await press('Escape');
    expect(s().overlay).toBeNull();
    // Another of its variants: still the same scan.
    const r = await backend().call({ type: 'createVariant', scan: 'cs-1', from: { type: 'auto' }, name: null });
    if (r.type !== 'variantCreated') throw new Error('a variant');
    await s().openVariant('cs', { scan: 'cs-1', variant: r.variant });
    await settle();
    expect(s().overlay).toBeNull();
    await reopen();
    expect(s().overlay).toBe('newerSetup');
    await press('KeyK');
    expect(s().toastMsg).toBe(
      'This scan keeps the setup it was made with — it asks again if “Copy stand · Valoi” is edited again',
    );
    expect(shown()).toEqual([false, false, false]);
    await reopen();
    expect(s().overlay).toBeNull();
    await edit({ k1: 0.02 });
    await reopen();
    expect(dialog()).toContain('Now mirrored');
    expect(dialog()).toContain('Another lens distortion.');
  });
});
