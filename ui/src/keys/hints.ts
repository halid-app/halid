// Key-hint lines as data: a hint names commands, never keys, and clicking one runs it, so the line is a toolbar.
import { runRef, type CommandRef } from '../commands';
import { modifierCap, type Modifier } from './chord';
import { keysText, type Family } from './describe';
import type { Scope } from './scopes';

export type HintSpec = {
  label: string;
  run?: CommandRef;
  /** One of the page's main decisions, drawn brighter than the rest. */
  strong?: boolean;
} & (
  | {
      keys: readonly CommandRef[];
      range?: boolean;
      block?: boolean;
      each?: boolean;
      family?: Family;
      /** Between keys, when not a space: "⌘J / ⌘K". */
      separator?: string;
    }
  /** A modifier that changes other keys, e.g. "⇧ ×4". */
  | { modifier: Modifier }
);

export interface KeyHint {
  k: string;
  t: string;
  onClick?: () => void;
  strong?: boolean;
}

export const show = (command: CommandRef, label: string): HintSpec => ({ keys: [command], label });

/** Clicking it runs the command. */
export const act = (command: CommandRef, label: string): HintSpec => ({ keys: [command], label, run: command });

/** Help (⌘? on macOS, F1 elsewhere; FR-HELP-03): first on every hint line, so it's found. */
export const helpHint = (): KeyHint => resolveHints([act('help.open', 'help')], ['global'])[0];

export const resolveHints = (specs: readonly HintSpec[], scopes: readonly Scope[]): KeyHint[] =>
  specs.map((h) => {
    const run = h.run;
    return {
      k:
        'modifier' in h
          ? modifierCap(h.modifier)
          : keysText(h.keys, {
              scopes,
              range: h.range,
              block: h.block,
              each: h.each,
              family: h.family,
              separator: h.separator,
            }),
      t: h.label,
      onClick: run && (() => void runRef(run)),
      strong: h.strong,
    };
  });
