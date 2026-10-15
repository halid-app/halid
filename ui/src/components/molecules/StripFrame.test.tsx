// A thumbnail in its place on a strip: the library's and roll page's strips
// and the sleeves have no frame layout, so its picture tells its shape.
import { fireEvent, render } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { StripFrame } from './StripFrame';

/** The picture's box in its place, in percent: left, top, width, height. */
const box = (el: HTMLElement) => {
  const { left, top, width, height } = el.querySelector<HTMLElement>('[data-component="Frame"]')!.style;
  return [left, top, width, height].map(parseFloat);
};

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
});
