// A text field's suggestions (FR-LIB-06): the core says what a field offers (halid-state's suggest.rs).
import type { NameField, RollId } from '../backend/contract.gen';
import { clampIndex } from '../lib/lists';
import type { SliceHost } from './slice';

export interface SuggestState {
  /** The list open under a field: the field's id, what it offers, the one chosen (−1: none yet). */
  suggest: { field: string; items: string[]; hi: number } | null;
}

export const initialSuggest = (): SuggestState => ({ suggest: null });

export interface SuggestActions {
  /** What the core says `names` offers for `typed`, from the library's rolls but `roll`; none closes the list. */
  offerSuggestions(
    field: string,
    ask: { names: NameField; typed: string; roll: RollId | null },
    take: (text: string) => void,
  ): Promise<void>;
  hideSuggestions(field?: string): void;
  moveSuggestion(by: number): void;
  takeSuggestion(item?: string): void;
}

export type SuggestHost = SliceHost<SuggestState>;

export function suggestActions(host: SuggestHost): SuggestActions {
  let take: ((text: string) => void) | null = null;
  /** The field asked for last, until it's hidden, and how many asks there have been: a reply to an older one is dropped. */
  let asking: string | null = null;
  let asks = 0;
  const hide = () => {
    take = null;
    asking = null;
    host.set({ suggest: null });
  };
  return {
    async offerSuggestions(field, { names, typed, roll }, fill) {
      const ask = ++asks;
      asking = field;
      const reply = await host.send({ type: 'suggestNames', field: names, typed, roll });
      if (ask !== asks || asking !== field || reply?.type !== 'suggestions') return;
      const items = reply.names;
      if (!items.length) return hide();
      const now = host.state().suggest;
      // Typing on keeps the choice if it's still offered.
      const kept = now?.field === field && now.hi >= 0 ? items.indexOf(now.items[now.hi]) : -1;
      take = fill;
      host.set({ suggest: { field, items, hi: kept } });
    },
    hideSuggestions(field) {
      if (!field || host.state().suggest?.field === field || asking === field) hide();
    },
    moveSuggestion(by) {
      const s = host.state().suggest;
      if (!s) return;
      const hi = s.hi < 0 ? (by > 0 ? 0 : s.items.length - 1) : clampIndex(s.hi + by, s.items.length);
      host.set({ suggest: { ...s, hi } });
    },
    takeSuggestion(item) {
      const s = host.state().suggest;
      const text = item ?? (s && s.hi >= 0 ? s.items[s.hi] : undefined);
      if (text === undefined || !take) return;
      take(text);
      hide();
    },
  };
}
