// Help (F1) leads every page's key-hint line, so it's found (FR-HELP-03): first,
// where a narrow window never drops it, and a click opens it.
import { act, render } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { App } from '../../App';
import { openEdit, s, settle } from '../../test/edit';

const helpHints = () => [...document.querySelectorAll('[data-component="KeyHintLine"] [data-part="help"]')];

describe('the key-hint line', () => {
  it('starts with Help in the library, and a click opens it', async () => {
    render(<App />);
    await settle();
    const [help] = helpHints();
    expect(help?.textContent).toBe('F1help');
    expect(help?.parentElement?.firstElementChild).toBe(help);
    act(() => (help as HTMLElement).click());
    expect(s().overlay).toBe('help');
  });

  it('has it in Edit too', async () => {
    await openEdit();
    expect(helpHints().map((h) => h.textContent)).toContain('F1help');
  });
});
