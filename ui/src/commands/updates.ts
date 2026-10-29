// Opt-in updates' commands (NFR-DIST-02): look now, and install the one found.
import { useApp } from '../store/app';
import { defineCommands } from './define';

const s = () => useApp.getState();

export const updateCommands = defineCommands({
  'updates.check': { title: 'Check for updates…', run: () => void s().checkUpdatesNow() },
  'update.install': { title: 'Install the update and restart', run: () => void s().installUpdate() },
});
