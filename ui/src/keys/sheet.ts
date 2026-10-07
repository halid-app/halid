// The shortcut sheet (`?`) as data: every row names commands, and its key
// caps come from the key map. The groups and wording follow the handoff.
import type { ArgsOf, CommandId, CommandRef } from '../commands';
import { correctionCommand } from '../commands/frame';
import type { LabControl } from '../backend/contract.gen';
import { STEP_GROUPS, STEP_NAMES } from '../domain/steps';
import { modifierCap } from './chord';
import { alternates, bindingsFor, capsFor, keyLabel, keysText, type Selection } from './describe';
import { preferences } from '../store/data';
import { COARSE } from './keymap';

export interface SheetRow {
  caps: string[];
  label: string;
}

export interface SheetGroup {
  title: string;
  rows: SheetRow[];
}

const row = (keys: readonly CommandRef[], label: string, sel: Selection & { range?: boolean } = {}): SheetRow => ({
  caps: capsFor(keys, sel),
  label,
});
const primary = (command: CommandId, label: string) => row([command], label, { first: true });

const lab = (k: LabControl, label: string) =>
  row([correctionCommand(k, 1), correctionCommand(k, -1)], label, { scopes: ['edit'] });

/** The sheet's groups, resolved against the current key map and step convention. */
export function shortcutSheet(): SheetGroup[] {
  const { steps } = preferences();
  return [
    {
      title: 'CORRECTIONS · EDIT',
      rows: [
        // TONE, then COLOUR, as the keys sit (SPEC §7.2).
        ...[...STEP_GROUPS.tone, ...STEP_GROUPS.colour].map((k) =>
          lab(k, k === 'd' ? `Density + / −  (${steps.invertDensity ? 'lighter / darker' : 'darker / lighter'})` : `${STEP_NAMES[k]} + / −`),
        ),
        {
          caps: [modifierCap(COARSE)],
          label: `Hold with any of the above: ×${steps.coarseMultiplier} steps`,
        },
        row(['frame.reset'], 'Reset frame to auto'),
        row(['frame.copyPrevious'], "Copy previous frame's steps"),
      ],
    },
    {
      title: 'ACCEPT & MOVE',
      rows: [
        row(['frame.accept'], 'Accept frame'),
        row(['frame.toggleAccept'], 'Toggle accepted · unskips a skipped frame'),
        row(['strip.accept'], 'Accept strip, go to next strip'),
        row(['frame.applyToRemaining'], 'Apply steps to remaining frames'),
        row(['frame.skip'], 'Skip / unskip frame'),
        row(['frame.previous', 'frame.next'], 'Previous / next frame', { family: 'named' }),
        row(['strip.previous', 'strip.next'], 'Previous / next strip  ·  roll in library', { family: 'named' }),
        row(['frame.first', 'frame.last'], 'First / last frame'),
      ],
    },
    {
      title: 'VIEW',
      rows: [
        row(['review.cycleLayout'], 'Review layout: overview → strip → single  ·  strips ↔ sleeves (library)'),
        row(['view.toggleEdit'], 'Review ↔ edit frame'),
        row(['view.before'], 'Hold: show before image'),
        row(['shortcuts.toggle'], 'This sheet'),
        row(['nav.back'], 'Close overlay, otherwise previous page'),
      ],
    },
    {
      title: 'GO',
      rows: [
        row(['nav.up'], 'Back one level'),
        row(['nav.library'], 'Library'),
        row(['export.open'], 'Export'),
        row(['import.open'], 'Import'),
        // The frame's history in Review and Edit, the library's elsewhere: the same keys.
        row(['frame.undo', 'frame.redo'], 'Undo / redo'),
        row(['library.search'], 'Search library', { family: 'ctrl' }),
        row(['roll.setPick'], 'Set as pick (roll page)'),
      ],
    },
    {
      title: 'SLEEVE PAGE',
      rows: [
        row(['sleeve.openScan'], 'Open scanning'),
        row(['sleeve.openRoll'], 'Edit roll page'),
        row(['sleeve.previous', 'sleeve.next'], 'Previous / next page', { family: 'named' }),
        row(['sleeve.close'], 'Close'),
      ],
    },
    {
      title: 'EVERYWHERE',
      rows: [
        primary('palette.open', `Command palette (also ${alternates('palette.open')})`),
        primary('palette.next', `Next item in palette (also ${alternates('palette.next')})`),
        primary('palette.previous', `Previous item (in palette; also ${alternates('palette.previous')})`),
        row(['focus.next'], `Focus next control · ${keyLabel('focus.blur', ['textInput'])} returns`),
        row(['view.cycleSurround'], 'Cycle surround (review and edit, each remembered)'),
        row(['view.halfPageDown', 'view.halfPageUp'], 'Scroll half a page down / up'),
        row(['edit.tab'], `Edit tabs ${editTabs().join(' … ')}`, { range: true }),
      ],
    },
    {
      title: 'LIBRARY · ROLL · IMPORT · REVIEW',
      rows: [
        row(['library.down', 'library.up'], `Down / up (same as ${named('library.down', 'library.up')})`, {
          family: 'letter',
        }),
        row(['library.left', 'library.right'], `Left / right (same as ${named('library.left', 'library.right')})`, {
          family: 'letter',
        }),
        row(['library.first'], 'First roll'),
        row(['library.last'], 'Last roll'),
        primary('library.search', 'Search'),
        row(['library.openScan'], 'Open scanning'),
        row(['library.openSleeve'], 'Sleeve page (library)'),
        primary('roll.editFields', 'Edit roll fields (roll page)'),
        row(['import.back'], 'Previous step (import)'),
      ],
    },
  ];
}

const named = (...commands: CommandId[]) => keysText(commands, { family: 'named' });

/** The first and last Edit tab that has a key, from the bindings' arguments. */
function editTabs() {
  const tabs = bindingsFor(['edit.tab']).map((b) => (b.args as ArgsOf<'edit.tab'>).tab);
  return [tabs[0], tabs[tabs.length - 1]];
}
