import { describe, expect, it } from 'vitest';
import { blocks, compareVersions, parseChangelog, since, spans } from './changelog';

const CHANGELOG = `# Changelog

What changes in each release of Halid.

## 0.2.0 (2026-11-02)

### Features

- Something *new*, with \`code\`
  and a second line

#### A bigger change

Its paragraph, with a [link](docs/x.md)
over two lines.

### Fixes

- A **fix**

## 0.1.1 (2026-10-27)

### Fixes

- An older fix

## 0.1.0
`;

describe('the changelog', () => {
  it('reads its versions, newest first, with their dates', () => {
    const v = parseChangelog(CHANGELOG);
    expect(v.map((x) => [x.version, x.date])).toEqual([
      ['0.2.0', '2026-11-02'],
      ['0.1.1', '2026-10-27'],
      ['0.1.0', null],
    ]);
  });

  it('splits a version into sections, changes, items and paragraphs', () => {
    expect(blocks(parseChangelog(CHANGELOG)[0].lines)).toEqual([
      { kind: 'section', text: 'Features' },
      { kind: 'item', text: 'Something *new*, with `code` and a second line' },
      { kind: 'change', text: 'A bigger change' },
      { kind: 'para', text: 'Its paragraph, with a [link](docs/x.md) over two lines.' },
      { kind: 'section', text: 'Fixes' },
      { kind: 'item', text: 'A **fix**' },
    ]);
  });

  it('styles bold, italic and code, and shows a link as its text', () => {
    expect(spans('A **fix**, *new*, `code` and a [link](docs/x.md).')).toEqual([
      { text: 'A ' },
      { text: 'fix', style: 'bold' },
      { text: ', ' },
      { text: 'new', style: 'italic' },
      { text: ', ' },
      { text: 'code', style: 'code' },
      { text: ' and a ' },
      { text: 'link' },
      { text: '.' },
    ]);
  });

  it('orders versions as semantic versions do, a pre-release before its release', () => {
    expect(compareVersions('0.10.0', '0.9.0')).toBe(1);
    expect(compareVersions('0.9.0-beta.1', '0.9.0')).toBe(-1);
    expect(compareVersions('0.9.0-beta.2', '0.9.0-beta.10')).toBe(-1);
    expect(compareVersions('0.9.0-beta.1', '0.9.0-alpha.3')).toBe(1);
    expect(compareVersions('1.0.0', 'v1.0.0')).toBe(0);
    expect(compareVersions('mock', '1.0.0')).toBeNull();
  });

  it('says what’s new since a version, up to another', () => {
    const v = parseChangelog(CHANGELOG);
    expect(since(v, '0.1.0').map((x) => x.version)).toEqual(['0.2.0', '0.1.1']);
    expect(since(v, '0.1.0', '0.1.1').map((x) => x.version)).toEqual(['0.1.1']);
    expect(since(v, '0.2.0')).toEqual([]);
  });
});
