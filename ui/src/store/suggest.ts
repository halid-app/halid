// A text field's suggestions (FR-LIB-06), a slice of the app store: the
// list a focused camera or lens field offers, and the one chosen, so the key
// map's ↑ ↓ ↵ and Esc reach it. The field gives the list its items and the
// way to take one (domain/suggest.ts says what it offers).
import { clampIndex } from '../lib/lists';
import type { SliceHost } from './slice';

export interface SuggestState {
  /** The list open under a field: the field's id, what it offers, the one chosen (−1: none yet). */
  suggest: { field: string; items: string[]; hi: number } | null;
}

export const initialSuggest = (): SuggestState => ({ suggest: null });

export interface SuggestActions {
  /** Offer these under `field`; `take` fills it with one. None to offer closes the list. */
  showSuggestions(field: string, items: string[], take: (text: string) => void): void;
  hideSuggestions(field?: string): void;
  moveSuggestion(by: number): void;
  /** Fill the field with the chosen one. */
  takeSuggestion(item?: string): void;
}

/** What the suggestions need from the app store they live in. */
export type SuggestHost = SliceHost<SuggestState>;

export function suggestActions(host: SuggestHost): SuggestActions {
  let take: ((text: string) => void) | null = null;
  const hide = () => {
    take = null;
    host.set({ suggest: null });
  };
  return {
    showSuggestions(field, items, fill) {
      if (!items.length) return hide();
      const now = host.state().suggest;
      // Typing on keeps the choice if it's still offered.
      const kept = now?.field === field && now.hi >= 0 ? items.indexOf(now.items[now.hi]) : -1;
      take = fill;
      host.set({ suggest: { field, items, hi: kept } });
    },
    hideSuggestions(field) {
      if (!field || host.state().suggest?.field === field) hide();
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
