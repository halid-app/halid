// ⌘ ⌥ ⇧ on macOS, where a Ctrl binding is pressed with ⌘, and Ctrl Alt ⇧ elsewhere (FR-KEY-03).
let mac = typeof navigator !== 'undefined' && /Mac/.test(navigator.userAgent);

export const isMac = () => mac;

/** For tests. */
export function writeKeysAsMac(on: boolean) {
  mac = on;
}
