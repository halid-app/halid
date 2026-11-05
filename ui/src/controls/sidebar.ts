// Edit's sidebar tabs as rows (SPEC §10.2): what each tab holds, from the
// active frame, its variant and the view. Lab's steps are drawn by its own
// component, with the recipe's rows under them; every other tab is rows.
// The variant's settings are changed here; the roll page only shows them (FR-LIB-13).
import type {
  Control,
  CornerOrigin,
  FrameView,
  NamePreview,
  Op,
  TokenSpec,
  VariantView,
} from '../backend/contract.gen';
import { noteOf } from '../domain/controls';
import { baseText, levelsText } from '../domain/density';
import type { DetailTab } from '../domain/types';
import { keyLabel, keysText } from '../keys/describe';
import type { Values } from '../store/data';
import type { EditMode, ModeKind } from '../store/mode';
import { exportRows, type ExportActions, type ExportInput } from './export';
import { settingControl, viewToggle, type Specs } from './model';
import { recipeChoiceRows, type RecipesInput } from './recipe';
import { controlRow, diffText, changedIn, group, note, settingRows, type Row } from './rows';

export interface SidebarInput {
  specs: Specs;
  frame: FrameView;
  variant: VariantView;
  /** The scan's frames. */
  frames: number;
  clipping: boolean;
  fineTune: boolean;
  mode: EditMode | null;
  /** The user's settings (the Export tab's), and the template's tokens. */
  preferences: Values;
  tokens: TokenSpec[];
  /** The Export tab's preview of the frame on show. */
  namePreview: NamePreview | null;
  /** How many frames are selected in Review: 1 without a selection (FR-ROLL-03). */
  selected: number;
  /** The export presets (FR-EXP-08). */
  presets: ExportInput['presets'];
  /** The recipe library, for the variant's recipe (FR-ADJ-06). */
  recipes: RecipesInput;
}

export interface SidebarActions {
  control(control: Control, op: Op, drag?: boolean): void;
  setClipping(on: boolean): void;
  setFineTune(on: boolean): void;
  startMode(kind: ModeKind): void;
  cancelMode(): void;
  detectAgain(): void;
  resetCrop(): void;
  /** The frame's crop and rotation to the selection, or to every frame (FR-GEO-08). */
  geometryTo(to: 'selection' | 'roll'): void;
  /** The variant's recipe, or none (FR-ADJ-06). */
  setRecipe(recipe: string | null): void;
  /** The Export tab's: the export settings'. */
  export: ExportActions;
}

const allFrames = (n: number) => `APPLIES TO ALL ${n} FRAMES`;

/** Where the frame's corners came from (FR-GEO-01). */
const CORNERS = {
  detected: 'DETECTED',
  unsure: 'DETECTED · CHECK CROP',
  placed: 'PLACED by hand',
  none: 'NONE · the whole capture',
} as const satisfies Record<CornerOrigin | 'none', string>;

function rowsOf(tab: DetailTab, input: SidebarInput, act: SidebarActions): Row[] {
  const { specs, frame, variant } = input;

  /** A setting's row, with its value from the frame or the variant. */
  const setting = settingRows(
    specs,
    (spec) => (spec.scope === 'variant' ? variant.controls : frame.controls),
    act.control,
  );

  switch (tab) {
    // The steps are the tab's own component; under them, the recipe they sit on.
    case 'Lab':
      return recipeChoiceRows(variant, input.recipes, act.setRecipe);

    case 'Base': {
      const { base } = variant;
      const manual = base.mode === 'manual';
      const sampling = input.mode?.kind === 'base';
      const shown = sampling || manual ? 'manual' : 'auto';
      const spec = specs.baseMode;
      // Manual with nothing sampled yet starts the eyedropper; the backend
      // is told once there is a sample.
      const baseMode = (op: Op) => {
        const to = op.type === 'set' ? op.value : op.type === 'reset' ? 'auto' : shown === 'auto' ? 'manual' : 'auto';
        if (to === 'manual' && !manual && base.frame == null) return act.startMode('base');
        if (sampling) act.cancelMode();
        act.control('baseMode', op);
      };
      // The B&W source applies on B&W only (the registry says so), with a line on what it does.
      const bwSource = setting('bwSource');
      const explained = noteOf('bwSource', variant.controls.bwSource);
      return [
        group(allFrames(input.frames), true),
        ...setting('process'),
        ...bwSource,
        ...(bwSource.length && explained ? [note('bwSourceNote', '', explained, 'tertiary', true)] : []),
        ...(spec ? [controlRow(settingControl(spec, shown, baseMode))] : []),
        ...(sampling
          ? [
              note(
                'sampling',
                '',
                `Sampling — click or drag on the unexposed film edge, then press ${keyLabel('mode.apply')} to use it. ${keyLabel('mode.cancel')} or another tab cancels.`,
                'soft',
                true,
              ),
            ]
          : []),
        note('density', 'Base density', baseText(base.rgb), manual ? 'accent' : 'fg'),
        manual
          ? note(
              'from',
              'Sampled from',
              base.frame ? `Frame ${base.frame} · the rebate` : 'A patch of the rebate',
              'secondary',
            )
          : note('from', 'Estimated', 'From every frame’s rebate', 'secondary'),
        ...(manual && !sampling
          ? [
              {
                type: 'buttons' as const,
                key: 'resample',
                buttons: [{ id: 'sampleAgain', label: 'Sample again…', run: () => act.startMode('base') }],
              },
            ]
          : []),
      ];
    }

    case 'Levels': {
      const locked = frame.edit.levels;
      const { black, white } = frame.edit.fineTune;
      const moved = [...black, ...white].some((v) => v !== 0);
      const fineTune = input.fineTune || moved;
      const bw = variant.meta.filmType === 'bw';
      // Linked (always, on B&W): one black point and one white point move all three.
      const linked = bw || frame.controls.fineTuneLinked !== false;
      return [
        group('1 · AUTO LEVELS · THIS FRAME'),
        ...setting('levels'),
        note(
          'inUse',
          locked ? 'Locked at' : 'Now',
          levelsText(locked ?? frame.stats?.levels),
          locked ? 'accent' : 'soft',
        ),
        group(`2 · AUTO LEVELS · ${allFrames(input.frames)}`, true),
        ...setting('levelsFrom'),
        ...setting('clipLow'),
        ...setting('clipHigh'),
        controlRow(
          viewToggle(
            'clipping',
            {
              label: 'Show on frame',
              keys: keyLabel('edit.toggleClipping'),
              short: 'CLIP',
              tip: 'Dots mark shadows that turn pure black, stripes mark highlights that turn pure white.',
            },
            input.clipping,
            act.setClipping,
          ),
        ),
        group('3 · BY HAND · THIS FRAME'),
        controlRow(
          viewToggle(
            'fineTune',
            {
              label: 'Fine-tune',
              tip: 'Move black and white yourself, on top of auto. Rarely needed: D and K usually do it.',
            },
            fineTune,
            act.setFineTune,
          ),
        ),
        ...(fineTune
          ? [
              ...(bw ? [] : setting('fineTuneLinked')),
              ...(linked
                ? [
                    ...setting('blackR', { label: 'Black point', short: 'BK' }),
                    ...setting('whiteR', { label: 'White point', short: 'WH' }),
                  ]
                : (['blackR', 'blackG', 'blackB', 'whiteR', 'whiteG', 'whiteB'] as const).flatMap((c) => setting(c))),
            ]
          : []),
      ];
    }

    case 'Frame': {
      const origin = frame.edit.geometry.corners?.origin;
      return [
        group('THIS FRAME ONLY'),
        note('corners', 'Frame corners', CORNERS[origin ?? 'none'], origin === 'unsure' ? 'fg' : 'secondary'),
        {
          type: 'buttons',
          key: 'corners-actions',
          buttons: [
            { id: 'editCorners', label: 'Edit corners…', run: () => act.startMode('corners') },
            { id: 'detectAgain', label: 'Detect frame again', run: act.detectAgain },
          ],
        },
        ...setting('perspective'),
        ...setting('straighten'),
        ...setting('rotate', { keys: keysText(['edit.rotateLeft', 'edit.rotateRight']) }),
        ...setting('flip', { keys: keyLabel('edit.flip') }),
        {
          type: 'buttons',
          key: 'crop-actions',
          buttons: [
            { id: 'editCrop', label: 'Edit crop', keys: keyLabel('edit.crop'), run: () => act.startMode('crop') },
            { id: 'resetCrop', label: 'Reset to detected frame', run: act.resetCrop },
          ],
        },
        // FR-GEO-08: as kept, a share of each frame's own picture.
        group('CROP AND ROTATION TO'),
        {
          type: 'buttons',
          key: 'geometry-to',
          buttons: [
            ...(input.selected > 1
              ? [
                  {
                    id: 'geometrySelection',
                    label: `The ${input.selected} selected`,
                    run: () => act.geometryTo('selection'),
                  },
                ]
              : []),
            { id: 'geometryRoll', label: `Every frame · ${input.frames}`, run: () => act.geometryTo('roll') },
          ],
        },
      ];
    }

    case 'Export':
      return exportRows(
        { specs, values: input.preferences, tokens: input.tokens, preview: input.namePreview, presets: input.presets },
        act.export,
      );
  }
}

export interface SidebarTabView {
  tab: DetailTab;
  rows: Row[];
  /** A dot after its name: something on it is off its default. */
  changed: boolean;
  /** `TabDiff`. */
  diff: string;
}

/** Every tab, with its rows and what has changed on it. */
export function sidebarTabs(tabs: readonly DetailTab[], input: SidebarInput, act: SidebarActions): SidebarTabView[] {
  return tabs.map((tab) => {
    const rows = rowsOf(tab, input, act);
    const lab = input.frame.steps;
    const changed = tab === 'Lab' ? Object.values(lab).some((v) => v !== 0) : changedIn(rows).length > 0;
    return { tab, rows, changed, diff: diffText(rows) };
  });
}

export const sidebarRows = (tab: DetailTab, input: SidebarInput, act: SidebarActions) => rowsOf(tab, input, act);
