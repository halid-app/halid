// Keyboard control of the stock picker, the date picker and a field's
// suggestions. Focus stays in their text fields, so these run from the
// fields' key scopes, which a field declares only while its list is open:
// otherwise its keys are the text field's.
import { pickerStocks } from '../domain/stocks';
import { useApp } from '../store/app';
import { blurActive } from '../store/dom';
import { defineCommands } from './define';

const s = () => useApp.getState();
const stocks = () => pickerStocks(s().stock.q);

export const pickerCommands = defineCommands({
  // A camera or lens field's earlier values (FR-LIB-06).
  'suggest.next': { title: 'Next suggestion', run: () => s().moveSuggestion(1) },
  'suggest.previous': { title: 'Previous suggestion', run: () => s().moveSuggestion(-1) },
  // None chosen yet: nothing to take, and ↵ does what it does in the field.
  'suggest.take': {
    title: 'Use the suggestion',
    enabled: () => (s().suggest?.hi ?? -1) >= 0,
    run: () => s().takeSuggestion(),
  },
  'suggest.close': { title: 'Close the suggestions', run: () => s().hideSuggestions() },

  'template.nextToken': { title: 'Next token', run: () => s().tokenMove(1) },
  'template.previousToken': { title: 'Previous token', run: () => s().tokenMove(-1) },
  'template.insertToken': { title: 'Insert the token', run: () => s().insertTemplateToken() },
  'template.closeTokens': { title: 'Close the token list', run: () => s().closeTokenList() },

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
  'stock.addCustom': { title: 'Add the custom stock', run: () => void s().stockCustomAdd() },
  'stock.cancelCustom': { title: 'Back to the stock list', run: () => s().stockCustomCancel() },

  // With the calendar closed, arrows and Enter keep their normal meaning in the field.
  'date.move': {
    title: 'Move the date cursor',
    run: (a: { days?: number; months?: number }) => s().dpMove(a.days ?? 0, a.months ?? 0),
  },
  'date.pick': {
    title: 'Pick date',
    run: () => {
      const dp = s().dp;
      if (dp) s().dpPick(dp.hi);
    },
  },
  'date.close': {
    title: 'Close the calendar',
    run: () => {
      s().dpClose();
      blurActive();
    },
  },
  'date.leave': {
    title: 'Close the calendar and move on',
    run: () => {
      s().dpClose();
      return 'pass';
    },
  },
});
