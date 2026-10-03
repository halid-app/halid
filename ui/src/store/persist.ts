// What the UI remembers between sessions on its own, per window: the Edit
// sidebar's width and whether it is hidden (the handoff's `fc.sbW` and
// `fc.sbHidden`). Settings are the backend's; these are only the layout.
// Storage can be missing or refuse (a private window): then nothing is
// remembered and the defaults apply.

/** The sidebar's width: 380 px by default, between 320 and 560. */
export const SIDEBAR = { default: 380, min: 320, max: 560 } as const;

export interface SidebarLayout {
  width: number;
  hidden: boolean;
}

const KEYS = { width: 'fc.sbW', hidden: 'fc.sbHidden' } as const;

export const clampWidth = (w: number) => Math.round(Math.max(SIDEBAR.min, Math.min(SIDEBAR.max, w)));

const read = (key: string): string | null => {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
};

const write = (key: string, value: string) => {
  try {
    localStorage.setItem(key, value);
  } catch {
    // Not remembered: the defaults next time.
  }
};

export function loadSidebar(): SidebarLayout {
  const width = Number(read(KEYS.width));
  return { width: width ? clampWidth(width) : SIDEBAR.default, hidden: read(KEYS.hidden) === '1' };
}

export function saveSidebar({ width, hidden }: SidebarLayout) {
  write(KEYS.width, String(width));
  write(KEYS.hidden, hidden ? '1' : '0');
}
