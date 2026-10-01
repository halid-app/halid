// Keyboard control of the stock picker and the date picker. Focus stays in
// their text fields, so these run from the fields' key scopes.
import { searchStocks } from '../domain/stocks';
import { useApp } from '../store/app';
import { blurActive } from '../store/dom';
import { defineCommands } from './define';

const s = () => useApp.getState();
const stocks = () => searchStocks(s().stock.q);
const dateOpen = () => !!s().dp;

export const pickerCommands = defineCommands({
  'stock.next': { title: 'Next stock', run: () => s().stockMove(1, stocks().length) },
  'stock.previous': { title: 'Previous stock', run: () => s().stockMove(-1, stocks().length) },
  'stock.pick': {
    title: 'Choose stock',
    run: () => {
      const st = stocks()[s().stock.hi];
      if (st) s().stockPick(st);
    },
  },
  'stock.close': {
    title: 'Close the stock list',
    run: () => {
      s().stockClose();
      blurActive();
    },
  },

  // With the calendar closed, arrows and Enter keep their normal meaning in the field.
  'date.move': {
    title: 'Move the date cursor',
    enabled: dateOpen,
    run: (a: { days?: number; months?: number }) => s().dpMove(a.days ?? 0, a.months ?? 0),
  },
  'date.pick': { title: 'Pick date', enabled: dateOpen, run: () => s().dpPick(s().dp!.hi) },
  'date.close': {
    title: 'Close the calendar',
    enabled: dateOpen,
    run: () => {
      s().dpClose();
      blurActive();
    },
  },
  'date.leave': {
    title: 'Close the calendar and move on',
    enabled: dateOpen,
    run: () => {
      s().dpClose();
      return 'pass';
    },
  },
});
