// vitest starts the next test when one times out, but lets the late one run on: it must not reach the next one (#696).
import { describe, expect, it } from 'vitest';
import { openEdit, press, s, settle } from './edit';
import { step } from './late';

const later = () => {
  let done!: () => void;
  return [new Promise<void>((r) => (done = r)), () => done()] as const;
};

describe('a test past its timeout', () => {
  const [nextOpen, openedNext] = later();
  const [lateDone, lateStopped] = later();

  it.fails(
    'times out waiting for the next test',
    async () => {
      await nextOpen;
      await press('Digit3').finally(lateStopped);
    },
    50,
  );

  it('then presses no key in it', async () => {
    await openEdit('Lab');
    openedNext();
    await lateDone;
    await settle();
    expect(s().detailTab).toBe('Lab');
  });
});

describe('a test that times out inside act()', () => {
  const [lateActDone, lateActEnds] = later();

  it.fails(
    'times out',
    () =>
      step(async () => {
        await new Promise((r) => setTimeout(r, 100));
        lateActEnds();
      }),
    50,
  );

  it('then leaves the next test’s act()s working', async () => {
    // An act() of this test's own that ends after the late one's: React's act() scope is left broken.
    await step(async () => {
      await lateActDone;
      await new Promise((r) => setTimeout(r, 0));
    });
    await openEdit('Lab');
    await press('Digit3');
    expect(s().detailTab).toBe('Levels');
  });
});
