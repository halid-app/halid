// The one tooltip on show (`InfoTipPopover`), while the pointer is on its label, and the tip of the
// control keyboard focus is on, said in the status line, where it covers no other control.
import { create } from 'zustand';

export interface Tip {
  text: string;
  /** The label's box, in the viewport. */
  at: { left: number; top: number; bottom: number };
}

export interface FocusTip {
  text: string;
  /** The control's row: the tip goes once focus leaves it. */
  on: Element;
}

export const useTip = create<{ tip: Tip | null; focusTip: FocusTip | null }>()(() => ({ tip: null, focusTip: null }));

export const showTip = (tip: Tip) => useTip.setState({ tip });
export const hideTip = () => useTip.getState().tip && useTip.setState({ tip: null });
export const showFocusTip = (focusTip: FocusTip) => useTip.setState({ focusTip });
export const hideFocusTip = () => useTip.getState().focusTip && useTip.setState({ focusTip: null });
