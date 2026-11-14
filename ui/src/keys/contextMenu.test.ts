// NFR-PLAT-02: the webview's own context menu opens only where its Cut, Copy
// and Paste are wanted.
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { listenForContextMenu } from './contextMenu';

/** Whether a right-click on `el` would open the webview's menu. */
function opens(el: Element, init: MouseEventInit = {}) {
  const e = new MouseEvent('contextmenu', { bubbles: true, cancelable: true, ...init });
  el.dispatchEvent(e);
  return !e.defaultPrevented;
}

function add(html: string) {
  const host = document.body.appendChild(document.createElement('div'));
  host.innerHTML = html;
  return host.firstElementChild!;
}

let stop: () => void;
beforeEach(() => (stop = listenForContextMenu()));
afterEach(() => {
  stop();
  document.body.replaceChildren();
});

describe('the context menu', () => {
  it('opens nothing over the app: a label, a button, a frame', () => {
    expect(opens(add('<span>LIBRARY</span>'))).toBe(false);
    expect(opens(add('<button>Export</button>'))).toBe(false);
    expect(opens(add('<div data-component="Frame"><img alt=""></div>').querySelector('img')!)).toBe(false);
  });

  it('opens in a text field, and over text worth copying', () => {
    expect(opens(add('<input value="portra">'))).toBe(true);
    expect(opens(add('<textarea>notes</textarea>'))).toBe(true);
    const path = add('<span data-component="CopyableText"><b>/Volumes/Archive</b>/2026-09</span>');
    expect(opens(path.querySelector('b')!)).toBe(true);
  });

  it('opens with Alt while developing, for Inspect Element', () => {
    expect(import.meta.env.DEV).toBe(true);
    expect(opens(add('<span>LIBRARY</span>'), { altKey: true })).toBe(true);
  });
});
