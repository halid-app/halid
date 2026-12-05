// NFR-PLAT-02: a double-click's second click stays on the page its first click opened.
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { listenForCarriedClicks } from './carriedClicks';

let screen = 'library';
let heard: string[] = [];
let stop: () => void;
const button = () => document.body.querySelector('button')!;

/** One click of a sequence, as the browser sends it: its count in `detail`. */
function click(detail: number) {
  for (const type of ['mousedown', 'mouseup', 'click'])
    button().dispatchEvent(new MouseEvent(type, { bubbles: true, detail }));
  if (detail === 2) button().dispatchEvent(new MouseEvent('dblclick', { bubbles: true, detail }));
}

beforeEach(() => {
  screen = 'library';
  heard = [];
  document.body.innerHTML = '<button>Open</button>';
  for (const type of ['mousedown', 'click', 'dblclick']) button().addEventListener(type, (e) => heard.push(e.type));
  stop = listenForCarriedClicks(() => screen);
});
afterEach(() => {
  stop();
  document.body.replaceChildren();
});

describe('a double-click', () => {
  it('reaches what is under it when it stays on one page', () => {
    click(1);
    click(2);
    expect(heard).toEqual(['mousedown', 'click', 'mousedown', 'click', 'dblclick']);
  });

  it('ends on the page its first click opened', () => {
    click(1);
    screen = 'roll';
    click(2);
    click(3);
    expect(heard).toEqual(['mousedown', 'click']);
    click(1);
    expect(heard).toEqual(['mousedown', 'click', 'mousedown', 'click']);
  });

  it('lets a click from the keyboard through', () => {
    screen = 'roll';
    button().dispatchEvent(new MouseEvent('click', { bubbles: true, detail: 0 }));
    expect(heard).toEqual(['click']);
  });
});
