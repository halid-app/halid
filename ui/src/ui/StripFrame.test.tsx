// A thumbnail in its place on a strip: the library's and roll page's strips
// and the sleeves have no frame layout, so its picture tells its shape.
import { Profiler } from 'react';
import { fireEvent, render } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vitest';
import { StripFrame } from './StripFrame';

/** The picture's box in its place, in CSS pixels as set: left, top, width, height. */
const set = (el: HTMLElement) => {
  const { left, top, width, height } = el.querySelector<HTMLElement>('[data-component="Frame"]')!.style;
  return [left, top, width, height];
};

/** The picture's box in its place, in percent: left, top, width, height. */
const box = (el: HTMLElement) => {
  const [w, h] = [parseFloat(el.style.width), parseFloat(el.style.height)];
  return set(el).map((v, i) => (v.endsWith('px') ? (parseFloat(v) / (i % 2 ? h : w)) * 100 : parseFloat(v)));
};

afterEach(() => {
  window.devicePixelRatio = 1;
});

/** The thumbnail loads at `w` × `h` pixels. */
const load = (el: HTMLElement, w: number, h: number) => {
  const img = el.querySelector<HTMLImageElement>('img')!;
  Object.defineProperties(img, { naturalWidth: { value: w }, naturalHeight: { value: h } });
  fireEvent.load(img);
};

describe('a thumbnail in its place', () => {
  it('fills it at the format’s shape, and shows a portrait frame whole once its picture says so', () => {
    const { container } = render(<StripFrame picture={{ src: 'thumb.jpg' }} aspect={1.5} />);
    const place = container.firstElementChild as HTMLElement;
    expect(box(place)).toEqual([0, 0, 100, 100]);
    load(place, 171, 256);
    const [left, top, width, height] = box(place);
    expect([top, height]).toEqual([0, 100]);
    expect(width).toBeCloseTo(44.5, 0);
    expect(left).toBeCloseTo((100 - width) / 2);
  });

  it('a landscape thumbnail fills it', () => {
    const { container } = render(<StripFrame picture={{ src: 'thumb.jpg' }} width={120} height={80} />);
    const place = container.firstElementChild as HTMLElement;
    load(place, 256, 171);
    expect(box(place)).toEqual([0, 0, 100, 100]);
    expect([place.style.width, place.style.height]).toEqual(['120px', '80px']);
  });

  // A screen of strips holds hundreds of frames: a render for each thumbnail that lands made a steady scroll cost
  // far more than drawing its rows (#400).
  it('renders again only for a picture of another shape than its place’s', () => {
    let renders = 0;
    const strip = (
      <Profiler id="strip" onRender={() => renders++}>
        <StripFrame picture={{ src: 'a.jpg' }} aspect={1.5} />
        <StripFrame picture={{ src: 'b.jpg' }} width={120} height={80} />
        <StripFrame picture={{ src: 'c.jpg' }} aspect={1.5} />
      </Profiler>
    );
    const { container } = render(strip);
    const [a, b, c] = [...container.children] as HTMLElement[];
    renders = 0;
    load(a, 360, 240);
    load(b, 359, 240);
    expect(renders).toBe(0);
    load(c, 240, 360);
    expect(renders).toBe(1);
    expect(box(c)[2]).toBeCloseTo(44.4, 0);
  });

  it('in a place of known pixels, a portrait picture lies on whole device pixels', () => {
    window.devicePixelRatio = 2;
    const { container } = render(<StripFrame picture={{ src: 'thumb.jpg' }} width={125} height={83} />);
    const place = container.firstElementChild as HTMLElement;
    load(place, 171, 256);
    // 2:3 in 125 × 83: 55.4 CSS pixels wide from 34.8, its edges on device pixels 70 and 180.
    expect(set(place)).toEqual(['35px', '0px', '55px', '83px']);
  });
});
