// The scan-setup library's commands (FR-LENS-02): open it, move and pick in
// it, a new setup; "Change setup…" on the roll page, and its confirmation.
import { scansOf } from '../domain/rolls';
import { useApp } from '../store/app';
import { useData } from '../store/data';
import { defineCommands } from './define';

const s = () => useApp.getState();

/** The roll page's selected scan, named as the page names it. */
function selectedScan() {
  const { rowSel, rollId } = s();
  const d = useData.getState();
  const roll = rollId ? d.rolls[rollId] : undefined;
  const scan = roll && rowSel ? scansOf(roll, d.setups, d.flats).find((sc) => sc.id === rowSel.scan) : undefined;
  return scan && { scan: scan.id, name: scan.name };
}

export const setupCommands = defineCommands({
  'setups.open': { title: 'Scan-setup library', run: () => s().openSetups(null) },
  'setups.import': { title: 'Choose the import’s setup…', run: () => s().openSetups('import') },
  'setups.up': { title: 'Previous setup', run: () => s().moveSetup(-1) },
  'setups.down': { title: 'Next setup', run: () => s().moveSetup(1) },
  'setups.enter': { title: 'Pick the setup, or edit its name', run: () => s().enterSetup() },
  'setups.new': { title: 'New setup', run: () => void s().newSetup() },
  'setup.apply': { title: 'Render again with the setup', run: () => void s().applySetup() },
  'roll.changeSetup': {
    title: 'Change the scan’s setup…',
    enabled: () => s().screen === 'roll' && !!selectedScan(),
    run: () => s().openSetups(selectedScan() ?? null),
  },
});
