// A dense form's fields take the deck's size, and only inside it.
import { render } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { TextArea, TextField } from './Field';
import { FormGrid, FormLabel } from './Form';

const form = (dense: boolean) =>
  render(
    <FormGrid dense={dense}>
      <FormLabel>Name</FormLabel>
      <TextField aria-label="Name" />
      <FormLabel top>Notes</FormLabel>
      <TextArea aria-label="Notes" />
    </FormGrid>,
  ).container;

describe('FormGrid', () => {
  it('dense: its labels and fields are the deck’s size', () => {
    const c = form(true);
    expect(c.querySelector('label')!.className).toContain('text-small');
    expect(c.querySelector('input')!.className).toMatch(/\bh-6\.5\b.*\btext-small\b/);
    expect(c.querySelector('textarea')!.className).toContain('text-small');
  });

  it('otherwise roomier, and a field outside a form too', () => {
    const c = form(false);
    expect(c.querySelector('label')!.className).toContain('text-control');
    expect(c.querySelector('input')!.className).toMatch(/\bh-8\b.*\btext-body\b/);
    expect(render(<TextField aria-label="Alone" />).container.querySelector('input')!.className).toContain('h-8');
  });
});
