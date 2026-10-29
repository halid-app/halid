// A picture's fallback (FR-LIB-01): a frame's embedded preview, fetched only
// once its thumbnail can't be (one not made yet).
import { fireEvent, render } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { Frame } from './Frame';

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
});
