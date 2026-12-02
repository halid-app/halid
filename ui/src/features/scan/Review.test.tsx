// Review signs off on what it shows (§5.1, §5.3): accept strip takes the frames on show, a selection takes Enter, Space and X.
import { act, render } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { App } from '../../App';
import type { FrameView } from '../../backend/contract.gen';
import { checkCrop } from '../../domain/states';
import { useData } from '../../store/data';
import { d, press, s, settle } from '../../test/edit';

const states = (from: number, to: number) =>
  d()
    .open!.frameIds.slice(from, to + 1)
    .map((id) => d().frames[id].edit.state);

/** Review of the CineStill roll at frame 16: 1–15 accepted but 3, which is skipped; 16 corrected; the rest auto. */
async function review() {
  await s().openScan('cs', 15);
  render(<App />);
  await settle();
}

describe('accept strip', () => {
  it('takes the frames on show in each layout, and goes on to the next ones', async () => {
    await review();
    await press('KeyV'); // Strip: frames 16–18
    await press('Shift+Enter');
    await settle();
    expect(states(15, 18)).toEqual(['accepted', 'accepted', 'accepted', 'auto']);
    expect(s().active).toBe(18);
    expect(s().toastMsg).toBe('Accepted frames 16–18 · Ctrl Z undoes');
    await press('KeyV'); // Single: frame 19 alone
    await press('Shift+Enter');
    await settle();
    expect(states(18, 19)).toEqual(['accepted', 'auto']);
    expect(s().toastMsg).toBe('Accepted frame 19 · Ctrl Z undoes');
    await press('KeyV'); // Overview: the strip of frames 19–24
    await press('Shift+Enter');
    await settle();
    expect(states(18, 24)).toEqual(['accepted', 'accepted', 'accepted', 'accepted', 'accepted', 'accepted', 'auto']);
    expect(s().toastMsg).toBe('Accepted 5 of frames 19–24: the rest were accepted or skipped already · Ctrl Z undoes');
  });
});

describe('a selection', () => {
  it('takes Enter, Space and X together, nothing moving, the skipped frame left by accepting', async () => {
    await review();
    await act(async () => s().go(1)); // frame 2: accepted; 3 skipped; 4 accepted
    await press('Shift+ArrowRight');
    await press('Shift+ArrowRight');
    await press('Space');
    await settle();
    expect(states(1, 3)).not.toContain('accepted');
    expect(states(2, 2)).toEqual(['skipped']);
    await press('Enter');
    await settle();
    expect(states(1, 3)).toEqual(['accepted', 'skipped', 'accepted']);
    expect(s().active).toBe(3);
    await press('KeyX');
    await settle();
    expect(states(1, 3)).toEqual(['skipped', 'skipped', 'skipped']);
    await press('KeyX');
    await settle();
    expect(states(1, 3)).not.toContain('skipped');
  });
});

describe('N', () => {
  it('goes to the next frame still to decide, and Alt+N to the next marked CHECK CROP', async () => {
    await review();
    await act(async () => s().go(0));
    await press('KeyN');
    expect(s().active).toBe(15);
    await press('KeyN');
    expect(s().active).toBe(16);
    await press('Alt+KeyN');
    expect(checkCrop(d().frames[d().open!.frameIds[s().active]].edit)).toBe(true);
  });
});

describe('a frame not converted yet', () => {
  it('says CONVERTING where its EV goes; one whose RAW file is gone doesn’t', async () => {
    await review();
    const id = d().open!.frameIds[15];
    const caption = () => document.querySelectorAll('[data-component="FrameCaption"]')[15];
    const unconverted = (over: Partial<FrameView>) =>
      act(() =>
        useData.setState((x) => ({ frames: { ...x.frames, [id]: { ...x.frames[id], stats: null, ...over } } })),
      );
    expect(caption().querySelector('[data-component="MeterMark"]')).not.toBeNull();
    await unconverted({});
    expect(caption().querySelector('[data-component="Converting"]')?.textContent).toBe('CONVERTING');
    await unconverted({ missing: true });
    expect(caption().querySelector('[data-component="Converting"]')).toBeNull();
  });
});

describe('a scan whose drive goes', () => {
  it('shows Locate… over the frames in Strip and Single too', async () => {
    await review();
    await press('KeyV');
    expect(document.querySelector('[data-component="OfflineBanner"]')).toBeNull();
    act(() => useData.setState((x) => ({ open: x.open && { ...x.open, offline: true } })));
    for (const layout of ['ReviewFocus', 'ReviewFocus', 'ReviewGrid']) {
      expect(
        document.querySelector(`[data-component="${layout}"] [data-component="OfflineBanner"]`)?.textContent,
      ).toContain('Locate…');
      await press('KeyV');
    }
  });
});
