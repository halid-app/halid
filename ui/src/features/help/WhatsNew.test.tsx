// What's new (NFR-DIST-02) on the rendered app and the mock backend: once on
// the first start after an update, with the releases since the version that
// ran before; never on a first start, which has the welcome, nor when the
// version is the same; and from Help, every release. The changelog's
// Markdown: its parts, a link that opens Halid's GitHub, and no image or HTML.
import { fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { App } from '../../App';
import { createMockBackend, recorded } from '../../backend/mock';
import { parseChangelog } from '../../domain/changelog';
import { ChangelogText } from './ChangelogText';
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
    await start({ updatedFrom: '0.1.0' });
    expect(s().overlay).toBe('whatsNew');
    expect(text()).toContain('What’s new in Halid 0.2.0');
    expect(text()).toContain('2 Nov 2026');
    expect(shown()).toEqual(['0.2.0']);
    // The title names it: no heading of its own.
    expect(text()).not.toContain('THIS VERSION');
    expect(text()).toContain(
      "Help's What's new lists every release's changes, and an update shows what's new in it, once.",
    );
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
    expect(shown()).toEqual(['0.2.0', '0.1.0']);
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

describe('the changelog’s Markdown', () => {
  const md = [
    '## 0.2.0 (2026-11-02)',
    '',
    '### Features',
    '',
    '#### A bigger change',
    '',
    '**Converting**',
    '',
    '- With `code`, *emphasis* and the [supported cameras](docs/cameras.md)',
    '- A [link elsewhere](https://example.com/x) <b>raw</b> ![a picture](https://example.com/p.png)',
    '',
    '## 0.1.0',
    '',
    '- Older',
  ].join('\n');

  async function show() {
    await startSession(() => createMockBackend());
    render(<ChangelogText versions={parseChangelog(md)} current="0.2.0" />);
  }

  it('shows each part as the app’s type: sections, changes, labels, lists', async () => {
    await show();
    expect(screen.getByRole('heading', { level: 3, name: /0\.2\.0/ }).textContent).toContain('Halid 0.2.0');
    expect(screen.getByRole('heading', { level: 4 }).textContent).toBe('Features');
    expect(screen.getByRole('heading', { level: 5 }).textContent).toBe('A bigger change');
    expect(screen.getByText('Converting').closest('p')?.className).toContain('font-semibold');
    expect(screen.getByText('code').tagName).toBe('CODE');
    expect(screen.getAllByRole('listitem')).toHaveLength(3);
    // The version that runs is marked.
    expect(document.querySelector('[data-version="0.2.0"]')?.textContent).toContain('THIS VERSION');
    expect(document.querySelector('[data-version="0.1.0"]')?.textContent).not.toContain('THIS VERSION');
  });

  it('opens a link to Halid’s GitHub in the browser; others are text, with no image or HTML', async () => {
    await show();
    recorded.opened.length = 0;
    fireEvent.click(screen.getByRole('button', { name: 'supported cameras' }));
    expect(recorded.opened).toEqual(['https://github.com/halid-app/halid/blob/main/docs/cameras.md']);
    expect(screen.queryByRole('button', { name: 'link elsewhere' })).toBeNull();
    expect(screen.getByText('link elsewhere').tagName).toBe('SPAN');
    expect(document.querySelector('img, b')).toBeNull();
    expect(document.body.textContent).not.toContain('<b>');
  });
});
