// A picture's fallback (FR-LIB-01), and one not made in time asked for again when a render lands (#389).
import { fireEvent, render } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import type { RenderStats } from '../backend/contract.gen';
import { Frame } from './Frame';

const stats = (): RenderStats => ({
  histogram: [],
  clipLow: 0,
  clipHigh: 0,
  ev: 0,
  levels: null,
  points: null,
  density: [],
});

describe('a frame', () => {
  it('fetches its fallback only when its picture fails', () => {
    const { container } = render(
      <Frame picture={{ src: 'thumb.jpg', fallback: 'embedded.jpg' }} width={60} height={40} />,
    );
    const srcs = () => [...container.querySelectorAll('img')].map((im) => im.getAttribute('src'));
    expect(srcs()).toEqual(['thumb.jpg']);
    fireEvent.error(container.querySelector('img')!);
    expect(srcs()).toEqual(['embedded.jpg', 'thumb.jpg']);
  });

  it('asks again for a picture that failed, and what lies under it, when the frame’s render lands', () => {
    const picture = { src: 'own.png?rev=3', placeholder: 'tile.png?rev=3' };
    const first = stats();
    const { container, rerender } = render(<Frame picture={picture} width={60} height={40} latestRender={first} />);
    const [tile, own] = container.querySelectorAll('img');
    fireEvent.error(own);
    expect(own.style.visibility).toBe('hidden');

    // The same render again (the frame re-rendered for another reason): nothing new to ask for.
    rerender(<Frame picture={picture} width={60} height={40} latestRender={first} />);
    expect([...container.querySelectorAll('img')]).toEqual([tile, own]);

    rerender(<Frame picture={picture} width={60} height={40} latestRender={stats()} />);
    const again = [...container.querySelectorAll('img')];
    expect(again.map((im) => im.getAttribute('src'))).toEqual(['tile.png?rev=3', 'own.png?rev=3']);
    expect(again[0]).not.toBe(tile);
    expect(again[1]).not.toBe(own);
    expect(again[1].style.visibility).not.toBe('hidden');
  });

  it('keeps the picture on show, over its placeholder too, while the next revision loads', () => {
    const at = (rev: number) => ({ src: `own.png?rev=${rev}`, placeholder: `tile.png?rev=${rev}` });
    const { container, rerender } = render(<Frame picture={at(3)} width={60} height={40} />);
    const shown = container.querySelectorAll('img')[1];
    fireEvent.load(shown);
    rerender(<Frame picture={at(4)} width={60} height={40} />);
    // One element: a new one would have nothing to paint, and the tile under it would show until it loaded.
    const next = container.querySelectorAll('img')[1];
    expect(next).toBe(shown);
    expect(next.getAttribute('src')).toBe('own.png?rev=4');
    expect(next.style.visibility).not.toBe('hidden');
  });

  it('starts a progressive picture over its placeholder at each revision', () => {
    const at = (rev: number) => ({ src: `detail.png?rev=${rev}`, placeholder: `tile.png?rev=${rev}` });
    const { container, rerender } = render(<Frame picture={at(3)} width={60} height={40} progressive />);
    const shown = container.querySelectorAll('img')[1];
    fireEvent.load(shown);
    rerender(<Frame picture={at(4)} width={60} height={40} progressive />);
    expect(container.querySelectorAll('img')[1]).not.toBe(shown);
  });

  it('leaves a picture that loaded alone when a render lands', () => {
    const picture = { src: 'tile.png?rev=3' };
    const { container, rerender } = render(<Frame picture={picture} width={60} height={40} latestRender={stats()} />);
    const shown = container.querySelector('img')!;
    fireEvent.load(shown);
    rerender(<Frame picture={picture} width={60} height={40} latestRender={stats()} />);
    expect(container.querySelector('img')).toBe(shown);
  });
});
