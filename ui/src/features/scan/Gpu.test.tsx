// GPU previews' mode in the app (FR-VIEW-05): the self-test's result, the
// CPU PREVIEW badge, a forced CPU setting and a lost context. jsdom has no
// WebGL2, so its self-test finds none; the renderer itself is tested in a
// browser (e2e/gpu.spec.ts) and the real app (e2e-app/gpu.e2e.ts).
import { act, fireEvent, screen } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { gpuFrame } from '../../gpu/frame';
import { d, openEdit, press, s, settle } from '../../test/edit';

const badge = () => document.querySelector('[data-component="CpuPreviewBadge"]');

beforeEach(() => {
  vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue(null);
});

describe('GPU previews', () => {
  it('without WebGL2 stay on the CPU: the header says so, unless CPU is set, and Preferences says why', async () => {
    await openEdit('Lab');
    expect(d().preview.status.type).toBe('untested');
    expect(badge()).toBeNull();
    await act(() => s().selfTest());
    await settle();
    expect(d().preview).toMatchObject({ gpu: false, fallback: true, status: { type: 'unavailable' } });
    expect(badge()?.textContent).toBe('CPU PREVIEW');
    await press('Ctrl+Comma');
    expect(document.querySelector('[data-component="PreferencesSheet"]')?.textContent).toContain(
      'UNAVAILABLE · WebGL2 isn’t available — previews use the CPU',
    );
    // Run again from the sheet: the same, said in a toast.
    fireEvent.click(screen.getByRole('button', { name: 'Run the self-test again' }));
    await settle();
    expect(s().toastMsg).toBe('GPU self-test failed — previews use the CPU');
    await act(() => s().setPreference('previewRendering', { type: 'set', value: 'cpu' }));
    await settle();
    expect(d().preview.fallback).toBe(false);
    expect(badge()).toBeNull();
  });

  it('a lost context goes back to the CPU, with the badge', async () => {
    await openEdit('Lab');
    await act(async () => gpuFrame().onLost());
    await settle();
    expect(d().preview).toMatchObject({ gpu: false, fallback: true, status: { type: 'lost' } });
    expect(badge()).not.toBeNull();
  });
});
