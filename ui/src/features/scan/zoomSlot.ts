import { createContext } from 'react';

/** Where Edit's zoom control is drawn: the frame panel, or with the sidebar hidden the frame's line (§10.2). */
export const ZoomSlot = createContext<{ slot: HTMLElement | null; setSlot: (el: HTMLElement | null) => void }>({
  slot: null,
  setSlot: () => {},
});
