// Half-page scrolling (`Ctrl+D` / `Ctrl+U`, SPEC §7.4), with the selection
// following the way nvim's does: it stays while it is still on screen, and
// otherwise jumps to the top row (scrolling down) or the bottom row (up),
// in the same column.
//
// A scroller says which list it holds with `data-scroller`, and each item in
// it carries its index in an attribute; FOLLOWERS says which attribute, and
// how that list reads and sets its selection. A scroller without a follower
// (a dialog, say) just scrolls.
import { useApp } from './app';
import { useData } from './data';

/** An item's box, relative to the scroller's viewport, and its index. */
export interface ItemBox {
  index: number;
  top: number;
  bottom: number;
  left: number;
}

/**
 * The item the selection moves to once the view is `height` tall, or null to
 * keep it: `selected` while it is fully on screen, else the top (down) or
 * bottom (up) row's item nearest its column.
 */
export function followTarget(
  items: readonly ItemBox[],
  height: number,
  selected: number,
  direction: 1 | -1,
): number | null {
  const onScreen = items.filter((b) => b.top >= 0 && b.bottom <= height);
  const current = items.find((b) => b.index === selected);
  if (!onScreen.length || (current && onScreen.includes(current))) return null;
  const rowTop = direction > 0 ? Math.min(...onScreen.map((b) => b.top)) : Math.max(...onScreen.map((b) => b.top));
  const row = onScreen.filter((b) => b.top === rowTop);
  const column = current?.left ?? 0;
  return row.reduce((best, b) => (Math.abs(b.left - column) < Math.abs(best.left - column) ? b : best)).index;
}

interface Follower {
  /** The attribute holding each item's index. */
  attr: string;
  selected(): number;
  select(index: number): void;
}

const s = () => useApp.getState();
const perStrip = () => useData.getState().open?.framesPerStrip ?? 6;

const FOLLOWERS: Record<string, Follower> = {
  /** The library: rolls in the strips view, sleeve pages in the grid. */
  lib: { attr: 'data-roll-row', selected: () => s().libSel, select: (i) => s().setLibSel(i) },
  /** Review's Overview: strips; the frame keeps its place in its strip. */
  review: {
    attr: 'data-strip-row',
    selected: () => Math.floor(s().active / perStrip()),
    select: (strip) => s().go(strip * perStrip() + (s().active % perStrip())),
  },
};

/** The element that scrolls: an open dialog's content, else the page's list. */
function scroller(): HTMLElement | null {
  const dialog = document.querySelector<HTMLElement>('[role="dialog"]');
  if (dialog) {
    const all = [dialog, ...dialog.querySelectorAll<HTMLElement>('*')];
    return all.find((el) => el.scrollHeight > el.clientHeight + 1) ?? null;
  }
  return document.querySelector<HTMLElement>('[data-scroller]');
}

/** Scroll half a page and let the selection follow. */
export function halfPage(direction: 1 | -1) {
  const sc = scroller();
  if (!sc) return;
  sc.scrollTop += (direction * sc.clientHeight) / 2;
  const follower = FOLLOWERS[sc.dataset.scroller ?? ''];
  if (!follower) return;
  const view = sc.getBoundingClientRect();
  const items = [...sc.querySelectorAll<HTMLElement>(`[${follower.attr}]`)].map((el): ItemBox => {
    const r = el.getBoundingClientRect();
    return {
      index: Number(el.getAttribute(follower.attr)),
      top: r.top - view.top,
      bottom: r.bottom - view.top,
      left: r.left - view.left,
    };
  });
  const target = followTarget(items, sc.clientHeight, follower.selected(), direction);
  if (target !== null) follower.select(target);
}
