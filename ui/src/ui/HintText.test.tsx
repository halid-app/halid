// A dialog's footer names its keys from the key map, run together or apart.
import { render } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { resolveHints, show } from '../keys/hints';
import { overlayScopes } from '../keys/scopes';
import { HintText } from './HintText';

describe('HintText', () => {
  it('runs the hints together with "·"', () => {
    const { container } = render(
      <HintText
        hints={resolveHints(
          [{ keys: ['queue.next', 'queue.previous'], each: true, label: 'choose' }, show('dialog.close', 'close')],
          overlayScopes('queue'),
        )}
      />,
    );
    expect(container.textContent).toBe('j k choose · Esc close');
  });

  it('or sets each apart', () => {
    const { container } = render(
      <HintText
        spaced
        hints={resolveHints(
          [
            { keys: ['palette.next', 'palette.previous'], each: true, separator: ' / ', label: 'move' },
            show('palette.run', 'run'),
          ],
          ['palette'],
        )}
      />,
    );
    expect([...container.querySelectorAll('span')].map((s) => s.textContent)).toEqual([
      'Ctrl J / Ctrl K move',
      '↵ run',
    ]);
  });
});
