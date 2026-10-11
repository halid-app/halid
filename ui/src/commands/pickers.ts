// Keyboard control of the stock picker and the date picker. Focus stays in
// their text fields, so these run from the fields' key scopes.
import { pickerStocks } from '../domain/stocks';
import { tokenList } from '../domain/template';
import { useApp } from '../store/app';
import { useData } from '../store/data';
import { blurActive } from '../store/dom';
import { defineCommands } from './define';

const s = () => useApp.getState();
const stocks = () => pickerStocks(s().stock.q);
const dateOpen = () => !!s().dp;
/** The list's keys are its own while a custom stock is being entered. */
const listing = () => !s().stock.custom;

/** The file name field's token list is open (v7's TokenCompletion). */
const listOpen = () => {
  const e = s().templateEdit;
  return !!tokenList(e.text, e.caret, useData.getState().catalog.tokens, e.list);
};

export const pickerCommands = defineCommands({
  'template.listTokens': {
    title: 'List the tokens at the cursor',
    enabled: () => !listOpen(),
    run: () => s().openTokenList(),
  },
  'template.nextToken': { title: 'Next token', enabled: listOpen, run: () => s().tokenMove(1) },
  'template.previousToken': { title: 'Previous token', enabled: listOpen, run: () => s().tokenMove(-1) },
  'template.insertToken': { title: 'Insert the token', enabled: listOpen, run: () => s().insertTemplateToken() },
  'template.closeTokens': { title: 'Close the token list', enabled: listOpen, run: () => s().closeTokenList() },

  'stock.next': { title: 'Next stock', enabled: listing, run: () => s().stockMove(1, stocks().length) },
  'stock.previous': { title: 'Previous stock', enabled: listing, run: () => s().stockMove(-1, stocks().length) },
  'stock.pick': {
    title: 'Choose stock',
    enabled: listing,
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
  'stock.addCustom': { title: 'Add the custom stock', run: () => void s().stockCustomAdd() },
  'stock.cancelCustom': { title: 'Back to the stock list', run: () => s().stockCustomCancel() },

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
