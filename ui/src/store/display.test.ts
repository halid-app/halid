// The display preferences applied (NFR-ACC-01): the theme on the page's
// root, Auto following the system's contrast setting as it changes, and the
// UI's scale through the platform, once per change.
import { act } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { recorded } from '../backend/mock';
import { useApp } from './app';
import { startSession } from './session';

const contrast = () => document.documentElement.dataset.contrast;
const set = (control: 'theme' | 'uiScale', value: string) =>
  act(() => useApp.getState().setPreference(control, { type: 'set', value }));

/** A system whose contrast setting the test turns. */
function system(more: boolean) {
  const listeners = new Set<() => void>();
  const media = {
    matches: more,
    addEventListener: (_: string, f: () => void) => listeners.add(f),
    removeEventListener: (_: string, f: () => void) => listeners.delete(f),
  };
  vi.stubGlobal('matchMedia', () => media);
  return (to: boolean) => {
    media.matches = to;
    for (const f of listeners) f();
  };
}

afterEach(() => vi.unstubAllGlobals());

describe('the display', () => {
  it('is standard unless chosen, or asked for by the system under Auto', async () => {
    expect(contrast()).toBeUndefined();
    await set('theme', 'highContrast');
    expect(contrast()).toBe('high');
    await set('theme', 'standard');
    expect(contrast()).toBeUndefined();
  });

  it('under Auto, follows the system’s contrast setting as it changes', async () => {
    const turn = system(true);
    await startSession();
    expect(contrast()).toBe('high');
    turn(false);
    expect(contrast()).toBeUndefined();
    // Chosen, it stays.
    await set('theme', 'highContrast');
    turn(true);
    turn(false);
    expect(contrast()).toBe('high');
  });

  it('scales the UI through the platform, once per change', async () => {
    recorded.scales.length = 0;
    await set('uiScale', '150');
    await set('theme', 'highContrast');
    await set('uiScale', '200');
    expect(recorded.scales).toEqual([1.5, 2]);
  });
});
