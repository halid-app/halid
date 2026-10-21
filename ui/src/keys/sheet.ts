// The shortcut sheet (`?`) as data: every row names commands, and its key
// caps come from the key map. The groups and wording follow the handoff.
import type { CommandId, CommandRef } from '../commands';
import { correctionCommand } from '../commands/frame';
import { MOVES, resizes } from '../commands/mode';
import { PANS } from '../commands/view';
import type { LabControl } from '../backend/contract.gen';
import { FAR } from '../domain/region';
import { STEP_GROUPS, STEP_NAMES } from '../domain/steps';
import { REVEAL } from '../domain/exportJobs';
import { TOKEN_OPEN } from '../domain/template';
import { DETAIL_TABS } from '../domain/types';
import { keyCaps, modifierCap, parseKeys } from './chord';
import { CLIPBOARD } from './clipboardKeys';
import { alternates, bindingsFor, capsFor, keyLabel, keysText, type Selection } from './describe';
import { preferences } from '../store/data';
import { COARSE } from './keymap';
import type { Scope } from './scopes';

export interface SheetRow {
  caps: string[];
  label: string;
  /** The commands its keys run: none for a modifier or the clipboard's. */
  commands?: CommandId[];
}

export interface SheetGroup {
  title: string;
  rows: SheetRow[];
}

/** A row of these commands' keys; `also`: commands the same keys run in another place. */
const row = (
  keys: readonly CommandRef[],
  label: string,
  { also = [], ...sel }: Selection & { range?: boolean; also?: CommandId[] } = {},
): SheetRow => ({
  caps: capsFor(keys, sel),
  label,
  commands: [...keys.map((k) => (typeof k === 'string' ? k : k.command)), ...also],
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
          lab(
            k,
            k === 'd'
              ? `Density + / −  (${steps.invertDensity ? 'lighter / darker' : 'darker / lighter'})`
              : `${STEP_NAMES[k]} + / −`,
          ),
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
        row(['frame.accept'], 'Accept frame  ·  in Edit, then the next'),
        row(['frame.toggleAccept'], 'Toggle accepted · unskips a skipped frame'),
        row(['strip.accept'], 'Accept strip, go to next strip'),
        row(['frame.applyToRemaining'], 'Apply steps to remaining frames'),
        row(['frame.skip'], 'Skip / unskip frame  ·  in Edit, a skip goes to the next'),
        row(['frame.previous', 'frame.next'], 'Previous / next frame', { family: 'named' }),
        row(['strip.previous', 'strip.next'], 'Previous / next strip  ·  roll in library', { family: 'named' }),
        row(['frame.first', 'frame.last'], 'First / last frame'),
      ],
    },
    {
      title: 'VIEW',
      rows: [
        row(['review.cycleLayout'], 'Review layout: overview → strip → single  ·  strips ↔ sleeves (library)', {
          also: ['library.toggleView'],
        }),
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
        row(['prefs.open'], 'Preferences'),
      ],
    },
    {
      title: 'LIBRARY · ROLL · IMPORT · REVIEW',
      rows: [
        row(['library.down', 'library.up'], `Down / up (same as ${named('library.down', 'library.up')})`, {
          family: 'letter',
          also: ['roll.down', 'roll.up'],
        }),
        row(['library.left', 'library.right'], `Left / right (same as ${named('library.left', 'library.right')})`, {
          family: 'letter',
        }),
        row(['library.first'], 'First roll'),
        row(['library.last'], 'Last roll'),
        primary('library.search', 'Search'),
        row(['library.openRoll'], 'Roll page (library)'),
        row(['library.openScan'], 'Open scanning'),
        row(['library.openSleeve'], 'Sleeve page (library)'),
        primary('roll.editFields', 'Edit roll fields (roll page)'),
        row(['import.back'], 'Previous step (import)'),
      ],
    },
    {
      title: 'EDIT · CONTROLS',
      rows: [
        row(['control.focusNext', 'control.focusPrevious'], 'Next / previous control in the sidebar'),
        row(['control.increase', 'control.decrease'], 'Adjust the focused control'),
        { caps: [modifierCap(COARSE), ...capsFor(['control.increase', 'control.decrease'])], label: 'Coarse steps' },
        row(['control.enter'], 'Next option · type a value (sliders)'),
        row(['control.previous'], 'Previous option'),
        row(['control.reset'], 'Reset the control to its default'),
        row(['control.leave'], 'Focus back to the image'),
        row(['edit.tab'], `Tabs: ${DETAIL_TABS.join(' ')}`, { range: true }),
      ],
    },
    {
      title: 'EDIT · VIEW & GEOMETRY',
      rows: [
        row(['edit.crop'], 'Crop mode'),
        row(['edit.rotateLeft', 'edit.rotateRight'], 'Rotate 90° left / right'),
        row(['edit.flip'], 'Flip horizontally'),
        row(['edit.toggleClipping'], 'Clipping warnings'),
        row(['view.zoomIn', 'view.zoomOut'], 'Zoom in / out'),
        row(['view.zoomFit'], 'Zoom to fit'),
        row(['view.zoom100'], 'Zoom 100%'),
        row(['edit.toggleSidebar'], 'Hide / show the sidebar'),
        row(PANS, `Pan when zoomed (${modifierCap(COARSE)} further)`),
      ],
    },
    {
      title: 'CROP MODE',
      rows: [
        row(MOVES, `Move the box (${modifierCap(COARSE)} ×${FAR})`),
        row(resizes(true), 'Push that edge out'),
        row(resizes(false), 'Pull that edge in'),
        row(['mode.straighten'], `Straighten −/+ 0.1° (${modifierCap(COARSE)} 1°)`),
        row(['mode.reset'], 'Reset to the detected frame'),
        row(['mode.apply'], 'Apply'),
        row(['mode.cancel'], 'Cancel'),
      ],
    },
    {
      title: 'CORNERS · SAMPLING',
      rows: [
        row(['mode.nextCorner', 'mode.previousCorner'], 'Next / previous corner'),
        row(MOVES, `Move corner or patch (${modifierCap(COARSE)} ×${FAR})`),
        row(resizes(true), `Grow the patch (${modifierCap(COARSE)} shrink)`),
        row(['mode.negative'], 'Negative ↔ converted'),
        row(['mode.zoomIn', 'mode.zoomOut'], 'Zoom in / out'),
        row(['mode.reset'], 'Back to detected corners'),
        row(['mode.apply'], 'Apply · use as film base'),
        row(['mode.cancel'], 'Cancel'),
      ],
    },
    {
      title: 'SETTINGS',
      rows: [
        // The clipboard's keys, not bindings (keys/clipboard.ts).
        { caps: keyCaps(parseKeys(CLIPBOARD.copy)), label: 'Copy the frame’s settings' },
        { caps: keyCaps(parseKeys(CLIPBOARD.paste)), label: 'Paste (last selection)' },
        row(['frame.pasteChoose'], 'Paste, choose what'),
        row(['frame.resetCorrections'], 'Reset all but geometry'),
        row(['variant.duplicateOpen'], 'Duplicate the variant'),
      ],
    },
    {
      title: 'ROLL PAGE',
      rows: [
        row(['roll.openVariant'], 'Open the variant'),
        row(['roll.newScan'], 'New scan of this roll'),
        row(['roll.newVariantFromAuto'], 'New variant from auto'),
        row(['roll.newVariant'], 'Duplicate the variant'),
        primary('roll.rename', `Rename the variant (also ${alternates('roll.rename')})`),
        row(['roll.changeSetup'], 'Change the scan’s setup'),
        row(['roll.removeScan'], 'Remove the scan from the library'),
        row(['roll.deleteVariant'], 'Delete the variant'),
      ],
    },
    {
      title: 'EXPORT',
      rows: [
        row(['export.open'], 'Export… (open variant · selected roll’s pick)'),
        row(['export.frame'], 'Export this frame… (review, edit)'),
        row(['queue.toggle'], 'Export queue, everywhere'),
        row(['export.toggleSettings'], 'Dialog: show / hide the settings'),
        row(['export.switchScope'], 'Dialog: whole roll ↔ this frame'),
        row(['export.all'], 'Dialog: export all'),
        // Typed, not bound: the field's own text opens the list.
        { caps: [TOKEN_OPEN], label: 'File name: list the tokens' },
        row(['app.quit'], 'Quit (asks while exporting)'),
      ],
    },
    {
      title: 'EXPORT QUEUE',
      rows: [
        row(['queue.next', 'queue.previous'], `Choose a job (also ${named('queue.previous', 'queue.next')})`, {
          family: 'letter',
        }),
        row(['queue.cancel'], 'Cancel the job — written frames stay'),
        row(['queue.reveal'], REVEAL),
        row(['queue.clear'], 'Clear finished jobs'),
        row(['dialog.close'], 'Close', { scopes: ['dialog'] }),
      ],
    },
    {
      // Several frames in Review (FR-ROLL-03).
      title: 'SELECTION',
      rows: [
        row(['select.previous', 'select.next'], 'Select the frames either side too'),
        row(['select.previousStrip', 'select.nextStrip'], 'By a strip'),
        row(['select.first', 'select.last'], 'To the first or last frame'),
        row(['select.clear'], 'One frame again'),
      ],
    },
    {
      // Preferences' Keys (FR-KEY-06).
      title: 'KEYS',
      rows: [
        row(
          ['keymap.next', 'keymap.previous'],
          `Choose an action (also ${keysText(['keymap.previous', 'keymap.next'], { family: 'named', ...KEYS })})`,
          { family: 'letter', ...KEYS },
        ),
        row(['keymap.change'], 'Change its key: press the new one', KEYS),
        row(['keymap.reset'], 'Back to the preset’s key'),
        row(['keymap.search'], 'Search the actions', { first: true, ...KEYS }),
      ],
    },
    {
      // Help (FR-HELP-03): its key, then its list's.
      title: 'HELP',
      rows: [
        row(['help.open'], 'Help, About, the flat-field guide'),
        row(
          ['help.next', 'help.previous'],
          `Choose (also ${keysText(['help.previous', 'help.next'], { family: 'named' })})`,
          { family: 'letter' },
        ),
        row(['help.run'], 'Open it'),
      ],
    },
  ];
}

const named = (...commands: CommandId[]) => keysText(commands, { family: 'named' });
/** The Keys dialog's own keys, not its search field's. */
const KEYS: Selection = { scopes: ['dialog.keymap'] };

/** The sheet in two parts: the rows whose keys work where it was opened, then the rest. */
export interface SheetFor {
  here: SheetGroup[];
  others: SheetGroup[];
}

/** Scopes every context has: what's bound there doesn't say where you are. */
const EVERYWHERE: ReadonlySet<Scope> = new Set(['global', 'dialog']);

/**
 * The sheet for `context`, the scopes in play where `?` was pressed
 * (FR-KEY-03): each group's rows with a key bound in one of them first, in
 * the sheet's order, then each group's other rows. A row without commands
 * (a modifier, the clipboard's keys) goes with the row before it, or the
 * one after. Only the rows that match `query` (every word in the row's text
 * or its keys) are left, and groups without any go.
 */
export function sheetFor(context: readonly Scope[], query = ''): SheetFor {
  const own = context.filter((s) => !EVERYWHERE.has(s));
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  const matches = (r: SheetRow) => {
    const texts = [r.label, r.caps.join(' '), r.caps.join('')].map((t) => t.toLowerCase());
    return words.every((w) => texts.some((t) => t.includes(w)));
  };
  const here: SheetGroup[] = [];
  const others: SheetGroup[] = [];
  for (const g of shortcutSheet()) {
    const live = g.rows.map((r) => (r.commands ? bindingsFor(r.commands, { scopes: own }).length > 0 : null));
    const at = (i: number) =>
      live[i] ??
      live
        .slice(0, i)
        .reverse()
        .find((l) => l !== null) ??
      live.find((l) => l !== null) ??
      false;
    const rows = (wanted: boolean) => g.rows.filter((r, i) => at(i) === wanted && matches(r));
    for (const [part, wanted] of [
      [here, true],
      [others, false],
    ] as const) {
      const kept = rows(wanted);
      if (kept.length) part.push({ ...g, rows: kept });
    }
  }
  return { here, others };
}
