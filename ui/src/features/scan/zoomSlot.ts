import { createContext } from 'react';

type Place = (el: HTMLElement | null) => void;

/** Where Edit's zoom is drawn (§10.2): its readout heads the frame panel, its tiles' progress under the corners; with the sidebar hidden both end the frame's line. */
export const ZoomSlot = createContext<{
  slot: HTMLElement | null;
  loadSlot: HTMLElement | null;
  setSlot: Place;
  setLoadSlot: Place;
}>({ slot: null, loadSlot: null, setSlot: () => {}, setLoadSlot: () => {} });
