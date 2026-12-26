// The shortcut sheet (`?`) as data: every row names commands, and its key caps come from the key map.
import { commandTitle, type CommandId, type CommandRef } from '../commands';
import { resizes } from '../commands/mode';
import type { LabControl } from '../backend/contract.gen';
import { FAR } from '../domain/region';
import { correctionCommand, STEP_GROUPS, STEP_NAMES } from '../domain/steps';
import { REVEAL } from '../domain/exportJobs';
import { TOKEN_OPEN } from '../domain/template';
import { DETAIL_TABS } from '../domain/types';
import { keyCaps, modifierCap, parseKeys } from './chord';
import { CLIPBOARD } from './clipboardKeys';
import { alternates, bindingsFor, capsFor, keyLabel, keysText, type Selection } from './describe';
import { matchesWords } from '../lib/search';
import { preferences } from '../store/data';
import { COARSE } from './keymap';
import type { Scope } from './scopes';

export interface SheetRow {
  caps: string[][];
  label: string;
  /** The commands its keys run: none for a modifier or the clipboard's. */
  commands?: CommandId[];
}

export interface SheetGroup {
  title: string;
  rows: SheetRow[];
}

const row = (keys: readonly CommandRef[], label: string, sel: Selection & { range?: boolean } = {}): SheetRow => ({
  caps: capsFor(keys, sel),
  label,
  commands: keys.map((k) => (typeof k === 'string' ? k : k.command)),
});
/** An action each place runs as its own command: one row while their keys agree, else a row for each place. */
function places(label: string, ...each: SheetRow[]): SheetRow[] {
  const keys = (r: SheetRow) => JSON.stringify(r.commands?.map((c) => keysText([c])));
  return each.every((r) => keys(r) === keys(each[0]))
    ? [{ ...each[0], label, commands: each.flatMap((r) => r.commands ?? []) }]
    : each;
}
const primary = (command: CommandId, label: string) => row([command], label, { first: true });
const titled = (command: CommandId, sel?: Selection) => row([command], commandTitle(command), sel);

const lab = (k: LabControl, label: string) =>
  row([correctionCommand(k, 1), correctionCommand(k, -1)], label, { scopes: ['edit'] });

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
          caps: [[modifierCap(COARSE)]],
          label: `Hold with any of the above: ×${steps.coarseMultiplier} steps`,
        },
        titled('frame.reset'),
        titled('frame.copyPrevious'),
        titled('edit.pickNeutral'),
        titled('edit.sampleBase'),
        titled('edit.lockLevels'),
      ],
    },
    {
      title: 'ACCEPT & MOVE',
      rows: [
        row(['frame.accept'], 'Accept frame  ·  in Edit, then the next'),
        row(['frame.toggleAccept'], 'Toggle accepted · unskips a skipped frame'),
        titled('strip.accept'),
        titled('frame.applyToRemaining'),
        row(['frame.skip'], 'Skip / unskip frame  ·  in Edit, a skip goes to the next'),
        titled('frame.nextUndecided'),
        titled('frame.nextCheckCrop'),
        row(['frame.previous', 'frame.next'], 'Previous / next frame', { family: 'named' }),
        row(['strip.previous', 'strip.next'], 'Previous / next strip  ·  roll in library', { family: 'named' }),
        row(['frame.first', 'frame.last'], 'First / last frame'),
      ],
    },
    {
      title: 'VIEW',
      rows: [
        ...places(
          'Review layout: overview → strip → single  ·  strips ↔ sleeves (library)',
          titled('review.cycleLayout'),
          titled('library.toggleView'),
        ),
        row(['library.cycleSort'], 'Library sort: shot date → scan date → stock → name'),
        titled('view.toggleEdit'),
        titled('view.before'),
        titled('shortcuts.toggle'),
        row(['nav.back'], 'Close overlay, otherwise previous page'),
      ],
    },
    {
      title: 'GO',
      rows: [
        titled('nav.up'),
        titled('nav.library'),
        row(['export.open'], 'Export'),
        row(['import.open'], 'Import'),
        ...places(
          'Undo / redo  ·  in Review, an accept or skip  ·  in the library, a deleted variant',
          row(['frame.undo', 'frame.redo'], 'Undo / redo on this frame (Edit)'),
          row(['review.undo', 'review.redo'], 'Undo / redo an accept or skip (Review)'),
          row(['library.undo', 'library.redo'], 'Undo / redo a deleted variant (library)'),
        ),
        titled('library.search', { family: 'ctrl' }),
        row(['roll.setPick'], 'Set as pick (roll page)'),
      ],
    },
    {
      title: 'SLEEVE PAGE',
      rows: [
        titled('sleeve.openRoll'),
        titled('sleeve.openScan'),
        row(['sleeve.previous', 'sleeve.next'], 'Previous / next page', { family: 'named' }),
        titled('sleeve.close'),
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
        ...places(
          `Down / up (same as ${named('library.down', 'library.up')})`,
          row(['library.down', 'library.up'], `Down / up (library, same as ${named('library.down', 'library.up')})`, {
            family: 'letter',
          }),
          row(['roll.down', 'roll.up'], `Down / up (roll page, same as ${named('roll.down', 'roll.up')})`, {
            family: 'letter',
          }),
        ),
        row(['library.left', 'library.right'], `Left / right (same as ${named('library.left', 'library.right')})`, {
          family: 'letter',
        }),
        titled('library.first'),
        titled('library.last'),
        row(['library.previousMonth', 'library.nextMonth'], 'Previous / next month (library, by date)'),
        primary('library.search', 'Search'),
        row(['library.openRoll'], 'Roll page (library)'),
        titled('library.openScan'),
        row(['library.openSleeve'], 'Sleeve page (library)'),
        row(['library.toggleFilters'], 'Filters (library)'),
        row(['library.locate'], 'Locate an offline roll’s folder (library)'),
        row(['library.remove'], 'Remove the roll from the library (library)'),
        primary('roll.editFields', 'Edit roll fields (roll page)'),
        row(['import.back'], 'Previous step (import)'),
        row(['import.chooseFolder'], 'Choose another folder (import)'),
        row(['import.previousFolder', 'import.nextFolder'], 'Previous / next folder beside it (import)', {
          family: 'named',
        }),
      ],
    },
    {
      title: 'EDIT · CONTROLS',
      rows: [
        row(['control.focusNext', 'control.focusPrevious'], 'Next / previous control in the sidebar'),
        row(['control.increase', 'control.decrease'], 'Adjust the focused control'),
        // The modifier once, held with either key, as `capsFor` writes "Ctrl = −".
        {
          caps: [[modifierCap(COARSE), ...capsFor(['control.increase', 'control.decrease']).flat()]],
          label: 'Coarse steps',
        },
        titled('control.enter'),
        row(['control.type'], 'Type a value into a slider', { range: true }),
        titled('control.previous'),
        titled('control.reset'),
        row(['control.leave'], 'Focus back to the image'),
        row(['edit.tab'], `Tabs: ${DETAIL_TABS.join(' ')}`, { range: true }),
      ],
    },
    {
      title: 'EDIT · VIEW & GEOMETRY',
      rows: [
        titled('edit.crop'),
        titled('edit.corners'),
        titled('edit.detectAgain'),
        row(['edit.rotateLeft', 'edit.rotateRight'], 'Rotate 90° left / right'),
        row(['edit.flip'], 'Flip horizontally'),
        titled('edit.flipScan'),
        titled('edit.turnScan'),
        titled('edit.toggleClipping'),
        row(['view.zoomIn', 'view.zoomOut'], 'Zoom in / out'),
        titled('view.zoomFit'),
        titled('view.zoom100'),
        titled('edit.toggleSidebar'),
        titled('edit.toggleFilmstrip'),
        row(['view.pan'], `Pan when zoomed (${modifierCap(COARSE)} further)`),
      ],
    },
    {
      title: 'CROP MODE',
      rows: [
        row(['mode.move'], `Move the box (${modifierCap(COARSE)} ×${FAR})`),
        row(resizes(true), 'Push that edge out'),
        row(resizes(false), 'Pull that edge in'),
        row(['mode.straighten'], `Straighten −/+ 0.1° (${modifierCap(COARSE)} 1°)`),
        row(['mode.reset'], 'Reset to the detected frame'),
        row(['mode.undo', 'mode.redo'], 'Undo / redo in the mode'),
        titled('mode.apply'),
        titled('mode.cancel'),
      ],
    },
    {
      title: 'CORNERS · SAMPLING',
      rows: [
        row(['mode.nextCorner', 'mode.previousCorner'], 'Next / previous corner or side'),
        row(['mode.move'], `Move corner, side or patch (${modifierCap(COARSE)} ×${FAR})`),
        row(['mode.edgeOut', 'mode.edgeIn'], 'Side to the next edge out / in'),
        row(resizes(true), `Grow the patch (${modifierCap(COARSE)} shrink)`),
        titled('mode.negative'),
        row(['mode.zoomIn', 'mode.zoomOut'], 'Zoom in / out'),
        row(['mode.reset'], 'Back to detected corners'),
        row(['mode.undo', 'mode.redo'], 'Undo / redo in the mode'),
        row(['mode.apply'], 'Apply · use as film base'),
        titled('mode.cancel'),
      ],
    },
    {
      title: 'SETTINGS',
      rows: [
        // The clipboard's keys, not bindings (keys/clipboard.ts).
        { caps: [keyCaps(parseKeys(CLIPBOARD.copy))], label: 'Copy the frame’s settings' },
        { caps: [keyCaps(parseKeys(CLIPBOARD.paste))], label: 'Paste (last selection)' },
        row(['frame.pasteChoose'], 'Paste, choose what'),
        titled('frame.resetCorrections'),
        row(['variant.duplicateOpen'], 'Duplicate the variant'),
      ],
    },
    {
      title: 'ROLL PAGE',
      rows: [
        row(['roll.openVariant'], 'Open the variant'),
        row(['roll.focusConversion'], 'Into the variant’s conversion settings'),
        row(['roll.newScan'], 'New scan of this roll'),
        titled('roll.newVariantFromAuto'),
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
        row(['export.open'], 'Export… (the variant open or selected · in the library, the roll’s pick)'),
        row(['export.frame'], 'Export this frame… (review, edit)'),
        row(['queue.toggle'], 'Export queue, everywhere'),
        row(['export.toggleSettings'], 'Dialog: show / hide the settings'),
        row(['export.switchScope'], 'Dialog: whole roll ↔ this frame'),
        row(['export.start'], 'Dialog: export, as its main button says'),
        row(['export.notSkipped'], 'Dialog: export every frame that isn’t skipped'),
        row(['export.all'], 'Dialog: export all, skipped frames included'),
        // Typed, not bound: the field's own text opens the list.
        { caps: [[TOKEN_OPEN]], label: 'File name: list the tokens' },
        row(['app.quit'], 'Quit (asks while exporting)'),
      ],
    },
    {
      title: 'EXPORT QUEUE',
      rows: [
        row(['queue.next', 'queue.previous'], `Choose a job (also ${named('queue.previous', 'queue.next')})`, {
          family: 'letter',
        }),
        row(['queue.cancel'], 'Cancel the job (a running one: press twice) — written frames stay'),
        titled('queue.retry'),
        row(['queue.reveal'], REVEAL),
        row(['queue.clear'], 'Clear finished jobs'),
        titled('dialog.close', { scopes: ['dialog'] }),
      ],
    },
    {
      title: 'SELECTION',
      rows: [
        row(['select.previous', 'select.next'], 'Select the frames either side too'),
        row(['select.previousStrip', 'select.nextStrip'], 'By a strip'),
        row(['select.first', 'select.last'], 'To the first or last frame'),
        row(['frame.accept', 'frame.toggleAccept', 'frame.skip'], 'Accept, toggle or skip them all, as one change'),
        titled('select.clear'),
      ],
    },
    {
      title: 'KEYS',
      rows: [
        row(
          ['keymap.next', 'keymap.previous'],
          `Choose an action (also ${keysText(['keymap.previous', 'keymap.next'], { family: 'named', ...KEYS })})`,
          { family: 'letter', ...KEYS },
        ),
        row(['keymap.change'], 'Change its key: press the new one', KEYS),
        titled('keymap.reset'),
        titled('keymap.search', { first: true, ...KEYS }),
      ],
    },
    {
      title: 'HELP',
      rows: [
        row(['help.open'], 'Help, About, the flat-field guide'),
        row(
          ['help.next', 'help.previous'],
          `Choose (also ${keysText(['help.previous', 'help.next'], { family: 'named' })})`,
          { family: 'letter' },
        ),
        titled('help.run'),
      ],
    },
  ];
}

const named = (...commands: CommandId[]) => keysText(commands, { family: 'named' });
/** The Keys dialog's own keys, not its search field's. */
const KEYS: Selection = { scopes: ['dialog.keymap'] };

export interface SheetFor {
  here: SheetGroup[];
  others: SheetGroup[];
}

/** Scopes every context has: what's bound there doesn't say where you are. */
const EVERYWHERE: ReadonlySet<Scope> = new Set(['global', 'dialog']);

/** A row without commands (a modifier, the clipboard's keys) goes with the row before it, or the one after. */
export function sheetFor(context: readonly Scope[], query = ''): SheetFor {
  const own = context.filter((s) => !EVERYWHERE.has(s));
  const matches = matchesWords(query);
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
    const rows = (wanted: boolean) =>
      g.rows.filter((r, i) => {
        const caps = r.caps.flat();
        return at(i) === wanted && matches(r.label, caps.join(' '), caps.join(''));
      });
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
