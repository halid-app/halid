// Report a problem (FR-HELP-05) opens one page, and the app can open no
// other site (NFR-PRIV-01): the capabilities allow the opener's open_url for
// the issue tracker's new-issue page, and Halid's GitHub pages the changelog
// links to.
import { describe, expect, it } from 'vitest';
import capabilities from '../../../app/capabilities/default.json';
import { ISSUES_NEW, REPO, reportUrl } from './help';

describe('Report a problem', () => {
  it('the app may open Halid’s GitHub and nothing else', () => {
    const opener = capabilities.permissions.filter((p) =>
      (typeof p === 'string' ? p : p.identifier).startsWith('opener:'),
    );
    expect(opener).toEqual([
      'opener:allow-reveal-item-in-dir',
      { identifier: 'opener:allow-open-url', allow: [{ url: `${ISSUES_NEW}*` }, { url: `${REPO}/*` }] },
    ]);
  });

  it('starts the issue with the diagnostics, every character kept', () => {
    const url = new URL(reportUrl('Halid 0.4.0 on macos aarch64\nLog: /a b/c&d.log'));
    expect(`${url.origin}${url.pathname}`).toBe(ISSUES_NEW);
    expect(url.searchParams.get('body')).toContain('Halid 0.4.0 on macos aarch64\nLog: /a b/c&d.log');
    expect([...url.searchParams.keys()]).toEqual(['body']);
  });
});
