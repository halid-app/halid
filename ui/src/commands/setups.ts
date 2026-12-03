// The scan-setup library's commands (FR-LENS-02).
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
  return roll && rowSel ? scansOf(roll, d.setups, d.flats).find((sc) => sc.id === rowSel.scan) : undefined;
}

export const setupCommands = defineCommands({
  'setups.open': { title: 'Scan-setup library', keywords: ['scan setups'], run: () => s().openSetups(null) },
  'setups.import': { title: 'Choose the import’s setup…', run: () => s().openSetups('import') },
  'setups.up': { title: 'Previous setup', run: () => s().moveSetup(-1) },
  'setups.down': { title: 'Next setup', run: () => s().moveSetup(1) },
  'setups.enter': { title: 'Pick the setup, or edit its name', run: () => s().enterSetup() },
  'setups.new': { title: 'New setup', run: () => void s().newSetup() },
  'setup.apply': { title: 'Render again with the setup', run: () => void s().applySetup() },
  'setup.takeNewer': { title: 'Use the setup as it is now', run: () => void s().takeNewerSetup() },
  'setup.keepOwn': { title: 'Keep the scan as it was made', run: () => void s().keepScanSetup() },
  'roll.changeSetup': {
    title: 'Change the scan’s setup…',
    enabled: () => !!selectedScan(),
    run: () => {
      const scan = selectedScan();
      s().openSetups(scan ? { scan: scan.id, name: scan.name } : null);
    },
  },
  'roll.locateFlat': {
    title: 'Locate the scan’s flat-field…',
    enabled: () => selectedScan()?.flat === 'missing',
    run: () => {
      const scan = selectedScan();
      if (scan) void s().locateFlat(scan.id, scan.name);
    },
  },
});
