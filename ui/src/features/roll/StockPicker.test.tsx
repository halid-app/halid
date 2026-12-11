// FR-LIB-03: a custom stock is entered with its process and ISO, and saved for reuse.
import { fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { backend } from '../../backend';
import { listenForKeys } from '../../keys/dispatcher';
import { useApp } from '../../store/app';
import { useData } from '../../store/data';
import { stopIfLate } from '../../test/late';
import { StockPicker } from './StockPicker';

const settle = async () => {
  stopIfLate();
  await backend().idle();
  await new Promise((r) => setTimeout(r, 0));
};

let stopKeys: () => void;
beforeEach(() => {
  stopKeys = listenForKeys();
  useApp.getState().openRoll('pt');
});
afterEach(() => stopKeys());

/** The roll page's picker, with `q` typed and "+ Add custom stock" chosen. */
function openForm(q: string) {
  render(<StockPicker target="roll" stock={useData.getState().rolls.pt.stock} />);
  const search = screen.getByRole('combobox');
  fireEvent.focus(search);
  fireEvent.change(search, { target: { value: q } });
  fireEvent.mouseDown(screen.getByText(`+ Add custom stock “${q}”`));
}

describe('a custom stock', () => {
  it('is entered with its process and ISO, and ↵ saves it and puts it on the roll', async () => {
    openForm('Lomo 400');
    const name = screen.getByLabelText('Name') as HTMLInputElement;
    const iso = screen.getByLabelText('ISO') as HTMLInputElement;
    expect([name.value, iso.value]).toEqual(['Lomo 400', '400']); // the speed in its name, to start with
    fireEvent.click(screen.getByRole('button', { name: 'B&W' }));
    fireEvent.change(iso, { target: { value: 'ISO 3200' } });
    expect(iso.value).toBe('3200');
    fireEvent.keyDown(name, { key: 'Enter', code: 'Enter' });
    await settle();
    const stock = { id: 'custom-lomo-400', name: 'Lomo 400', process: 'bw', iso: 3200 };
    expect(useData.getState().rolls.pt.stock).toEqual(stock);
    expect(useData.getState().customStocks).toContainEqual(stock);
  });

  it('can have no ISO, and Esc goes back to the list', async () => {
    openForm('Mystery bulk roll');
    expect((screen.getByLabelText('ISO') as HTMLInputElement).value).toBe('');
    fireEvent.keyDown(screen.getByLabelText('Name'), { key: 'Escape', code: 'Escape' });
    expect(screen.queryByLabelText('ISO')).toBeNull();
    expect(screen.getByRole('listbox')).toBeTruthy();
    // Typing goes on in the search, and the list stays open.
    expect(document.activeElement).toBe(screen.getByRole('combobox'));
    await new Promise((r) => setTimeout(r, 200));
    expect(useApp.getState().stock.open).toBe(true);
  });

  it('says what its process means for the conversion', () => {
    openForm('Bulk 250D');
    expect(screen.queryByRole('button', { name: 'E-6' })).toBeNull();
    fireEvent.click(screen.getByRole('button', { name: 'ECN-2' }));
    expect(screen.getByText(/ECN-2 motion-picture film is converted as C-41/)).toBeTruthy();
  });
});

describe('the picker', () => {
  it('stays open for a click on the form’s buttons, which WebKit doesn’t focus', async () => {
    openForm('Lomo 400');
    const bw = screen.getByRole('button', { name: 'B&W' });
    // Focus stays in the name field: the button's mousedown doesn't take it.
    expect(fireEvent.mouseDown(bw)).toBe(false);
    fireEvent.click(bw);
    await new Promise((r) => setTimeout(r, 200));
    expect(screen.getByLabelText('ISO')).toBeTruthy();
    expect(useApp.getState().stock.custom?.process).toBe('bw');
  });

  it('closes once focus has left it', async () => {
    openForm('Lomo 400');
    const outside = document.createElement('button');
    document.body.append(outside);
    outside.focus();
    await new Promise((r) => setTimeout(r, 200));
    expect(useApp.getState().stock.open).toBe(false);
    outside.remove();
  });
});
