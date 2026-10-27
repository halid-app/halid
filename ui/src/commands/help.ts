// Help (§6.13, FR-HELP-01..05): Help itself (`F1`), its list, and its pages:
// the flat-field guide, the welcome, the licences and what's new. Each page goes back to
// what it was opened over.
import { HELP_ENTRIES } from '../domain/help';
import { useApp } from '../store/app';
import { defineCommands } from './define';

const s = () => useApp.getState();

export const helpCommands = defineCommands({
  'help.open': { title: 'Help', run: () => s().openHelp() },
  'help.next': { title: 'Next', run: () => s().moveHelp(1) },
  'help.previous': { title: 'Previous', run: () => s().moveHelp(-1) },
  'help.run': {
    title: 'Open it',
    run: (_: void, ctx) => {
      const entry = HELP_ENTRIES[s().helpHi];
      if (entry) ctx.run(entry.command);
    },
  },
  'guide.open': { title: 'Flat-field guide', run: () => s().openHelpPage('guide') },
  'welcome.open': { title: 'Welcome', run: () => s().openHelpPage('welcome') },
  'help.licences': { title: 'Third-party licences', run: () => s().openHelpPage('licences') },
  'whatsNew.open': { title: 'What’s new', run: () => s().openHelpPage('whatsNew') },
  'help.report': { title: 'Report a problem…', run: () => void s().reportProblem() },
});
