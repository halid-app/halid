// The one tooltip on show (the handoff's `InfoTipPopover`): a label's
// explanation, while the pointer is on it.
import { create } from 'zustand';

export interface Tip {
  text: string;
  /** The label it explains, in the viewport. */
  at: { left: number; top: number; bottom: number };
}

export const useTip = create<{ tip: Tip | null }>()(() => ({ tip: null }));

export const showTip = (tip: Tip) => useTip.setState({ tip });
export const hideTip = () => useTip.getState().tip && useTip.setState({ tip: null });
