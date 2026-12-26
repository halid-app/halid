// Edit's sidebar tabs as rows (SPEC §10.2); Lab draws its own steps.
import type {
  Control,
  CornerOrigin,
  FrameView,
  NamePreview,
  Op,
  TokenSpec,
  VariantView,
} from '../backend/contract.gen';
import { baseText, levelsText } from '../domain/density';
import { correctionsText } from '../domain/steps';
import type { DetailTab } from '../domain/types';
import { key, keyLabel, keysText } from '../keys/describe';
import type { Values } from '../store/data';
import type { EditMode, ModeKind } from '../store/mode';
import { exportRows, type ExportActions, type ExportInput } from './export';
import { settingControl, viewToggle, type Specs } from './model';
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
  /** The user's settings: the Export tab's. */
  preferences: Values;
  tokens: TokenSpec[];
  namePreview: NamePreview | null;
  writable: ExportInput['writable'];
  /** In Review: 1 without a selection (FR-ROLL-03). */
  selected: number;
  presets: ExportInput['presets'];
}

export interface SidebarActions {
  control(control: Control, op: Op, drag?: boolean): void;
  setClipping(on: boolean): void;
  setFineTune(on: boolean): void;
  startMode(kind: ModeKind): void;
  cancelMode(): void;
  detectAgain(): void;
  /** The frame's placed corners teach its run of the roll, or stop (FR-GEO-11). */
  teachRoll(): void;
  resetCrop(): void;
  /** The frame's crop and rotation to the selection, or to every frame (FR-GEO-08). */
  geometryTo(to: 'selection' | 'roll'): void;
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

/** What placed corners that teach their run say (FR-GEO-11). */
const TEACHES = 'PLACED by hand · frame reference';
const REFERENCE_TIP =
  'Places the roll’s other frames marked CHECK CROP at this frame’s size. They stay marked, for you to check. Frames Halid was sure of, and those you placed or accepted, keep theirs.';
/** The Frame tab's button and the palette's entry: what pressing it does. */
export const referenceLabel = (teaches: boolean) =>
  teaches ? 'Stop using as frame reference' : 'Use as frame reference';
const STOP_REFERENCE_TIP = 'The roll’s frames marked CHECK CROP go back to where Halid found them.';

function rowsOf(tab: DetailTab, input: SidebarInput, act: SidebarActions): Row[] {
  const { specs, frame, variant } = input;

  const setting = settingRows(
    specs,
    (spec) => (spec.scope === 'variant' ? variant.controls : frame.controls),
    act.control,
  );

  switch (tab) {
    case 'Lab':
      return [];

    case 'Base': {
      const { base } = variant;
      const manual = base.mode === 'manual';
      const sampling = input.mode?.kind === 'base';
      const shown = sampling || manual ? 'manual' : 'auto';
      const spec = specs.baseMode;
      // Manual with nothing sampled yet starts the eyedropper; the backend is told once there is a sample.
      const baseMode = (op: Op) => {
        const to = op.type === 'set' ? op.value : op.type === 'reset' ? 'auto' : shown === 'auto' ? 'manual' : 'auto';
        if (to === 'manual' && !manual && base.frame == null) return act.startMode('base');
        if (sampling) act.cancelMode();
        act.control('baseMode', op);
      };
      return [
        group(allFrames(input.frames), true),
        ...(spec ? [controlRow(settingControl(spec, shown, baseMode, { keys: keyLabel('edit.sampleBase') }))] : []),
        ...(sampling
          ? [
              note(
                'sampling',
                '',
                [
                  'Sampling — click or drag on the unexposed film edge, or move the patch with the arrows, then press ',
                  key('mode.apply'),
                  ' to use it. ',
                  key('mode.cancel'),
                  ' or another tab cancels.',
                ],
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
                buttons: [
                  {
                    id: 'sampleAgain',
                    label: 'Sample again…',
                    keys: keyLabel('edit.sampleBase'),
                    run: () => act.startMode('base'),
                  },
                ],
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
        ...setting('levels', { keys: keyLabel('edit.lockLevels') }),
        note(
          'inUse',
          locked ? 'Locked at' : 'Now',
          levelsText(locked ?? frame.stats?.levels),
          locked ? 'accent' : 'soft',
        ),
        group(`2 · CLIPPING · ${allFrames(input.frames)}`, true),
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
      const teaches = !!frame.edit.geometry.teaches;
      return [
        group('THIS FRAME ONLY'),
        note(
          'corners',
          'Frame corners',
          teaches ? TEACHES : CORNERS[origin ?? 'none'],
          origin === 'unsure' ? 'fg' : 'secondary',
        ),
        {
          type: 'buttons',
          key: 'corners-actions',
          buttons: [
            {
              id: 'editCorners',
              label: 'Edit corners…',
              keys: keyLabel('edit.corners'),
              run: () => act.startMode('corners'),
            },
            {
              id: 'detectAgain',
              label: 'Detect frame again',
              keys: keyLabel('edit.detectAgain'),
              run: act.detectAgain,
            },
          ],
        },
        // FR-GEO-11: placed corners teach the frames detection wasn't sure of.
        ...(origin === 'placed'
          ? [
              {
                type: 'buttons' as const,
                key: 'teach',
                buttons: [
                  {
                    id: 'teachRoll',
                    label: referenceLabel(teaches),
                    tip: teaches ? STOP_REFERENCE_TIP : REFERENCE_TIP,
                    run: act.teachRoll,
                  },
                ],
              },
            ]
          : []),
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
            {
              id: 'geometryRoll',
              label: `Every frame · ${input.frames}`,
              all: true,
              run: () => act.geometryTo('roll'),
            },
          ],
        },
      ];
    }

    case 'Export':
      return exportRows(
        {
          specs,
          values: input.preferences,
          tokens: input.tokens,
          preview: input.namePreview,
          writable: input.writable,
          presets: input.presets,
        },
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

export function sidebarTabs(tabs: readonly DetailTab[], input: SidebarInput, act: SidebarActions): SidebarTabView[] {
  return tabs.map((tab) => {
    const rows = rowsOf(tab, input, act);
    // B&W's hidden C M Y and S, kept from C-41, aren't a change on show.
    const lab = correctionsText(input.variant.meta.filmType, input.frame.steps);
    const changed = tab === 'Lab' ? lab !== '' : changedIn(rows).length > 0;
    return { tab, rows, changed, diff: diffText(rows) };
  });
}

export const sidebarRows = (tab: DetailTab, input: SidebarInput, act: SidebarActions) => rowsOf(tab, input, act);
