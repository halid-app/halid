// What's new (NFR-DIST-02) on the rendered app and the mock backend: once on
// the first start after an update, with the releases since the version that
// ran before; never on a first start, which has the welcome, nor when the
// version is the same; and from Help, every release.
import { render } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { App } from '../../App';
import { createMockBackend } from '../../backend/mock';
import { startSession } from '../../store/session';
import { d, press, s, settle } from '../../test/edit';

const text = () => document.querySelector('[data-component="WhatsNewDialog"]')?.textContent ?? '';
const shown = () =>
  [...document.querySelectorAll('[data-component="WhatsNewDialog"] [data-version]')].map((v) =>
    v.getAttribute('data-version'),
  );

async function start(options: Parameters<typeof createMockBackend>[0]) {
  await startSession(() => createMockBackend(options));
  render(<App />);
  await settle();
}

describe('what’s new', () => {
  it('shows once after an update: the releases since the one that ran before', async () => {
    await start({ updatedFrom: '0.1.1' });
    expect(s().overlay).toBe('whatsNew');
    expect(text()).toContain('What’s new in Halid 0.2.0');
    expect(shown()).toEqual(['0.2.0']);
    expect(text()).toContain("Help's What's new lists every release's changes.");
    // Recorded, so the next start shows nothing.
    expect(d().preferences?.lastVersion).toBe('0.2.0');
    await press('Escape');
    expect(s().overlay).toBeNull();
  });

  it('isn’t shown on a first start, which has the welcome, and records the version', async () => {
    await start({ fresh: true, version: '0.2.0' });
    expect(s().overlay).toBe('welcome');
    expect(d().preferences?.lastVersion).toBe('0.2.0');
  });

  it('isn’t shown for the same version', async () => {
    await start({ updatedFrom: '0.2.0' });
    expect(s().overlay).toBeNull();
  });

  it('isn’t shown for an older version, which is recorded', async () => {
    await start({ updatedFrom: '0.3.0' });
    expect(s().overlay).toBeNull();
    expect(d().preferences?.lastVersion).toBe('0.2.0');
  });

  it('isn’t shown by the first version to record itself', async () => {
    await start({ version: '0.2.0' });
    expect(s().overlay).toBeNull();
    expect(d().preferences?.lastVersion).toBe('0.2.0');
  });

  it('Help opens it with every release, and it goes back to Help', async () => {
    await start({ version: '0.2.0' });
    await press('F1');
    for (let i = 0; i < 8 && !s().overlay?.startsWith('whatsNew'); i++) {
      if (
        document
          .querySelector('[data-component="HelpSheet"] [aria-current="true"]')
          ?.textContent?.includes('What’s new')
      )
        await press('Enter');
      else await press('ArrowDown');
    }
    expect(s().overlay).toBe('whatsNew');
    await settle();
    expect(text()).not.toContain('What’s new in Halid');
    expect(shown()).toEqual(['0.2.0', '0.1.1']);
    await press('Escape');
    expect(s().overlay).toBe('help');
  });

  it('says when the build carries no changelog', async () => {
    await start({ version: '0.2.0', changelog: null });
    await press('F1');
    s().openHelpPage('whatsNew');
    await settle();
    expect(text()).toContain('This build carries no changelog');
  });
});
