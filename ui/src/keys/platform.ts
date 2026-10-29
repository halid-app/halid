// How the platform writes keys (FR-KEY-03): ⌘ ⌥ ⇧ on macOS, where a Ctrl
// binding is pressed with ⌘ (chord.ts), and Ctrl Alt ⇧ elsewhere.
let mac = typeof navigator !== 'undefined' && /Mac/.test(navigator.userAgent);

/** Whether key caps are macOS's. */
export const isMac = () => mac;

/** For tests: write the keys as macOS does, or not. */
export function writeKeysAsMac(on: boolean) {
  mac = on;
}
