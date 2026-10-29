// Copy and paste of a frame's settings (FR-ROLL-01, -02), a slice of the app
// store: the paste dialog and its choice of groups. What was copied is the
// backend's (`useData().clipboard`); a paste goes onto every selected frame
// (FR-ROLL-03).
import type { FrameId, PasteGroup } from '../backend/contract.gen';
import { copiedText, PASTE_ALL, pastedText } from '../domain/paste';
import { clipboardLabel } from '../keys/clipboardKeys';
import { keyLabel } from '../keys/describe';
import { useData } from './data';
import { errorText } from './messages';
import type { OverlayHost } from './overlays';
import { selectedFrames, selectedRange, type SelectionState } from './selection';
import type { SliceHost } from './slice';

export interface ClipboardState {
  /** The paste dialog's choice of groups (FR-ROLL-02). */
  pasteChoice: PasteGroup[] | null;
}

export const initialClipboard = (): ClipboardState => ({ pasteChoice: null });

export interface ClipboardActions {
  /** Copy: the active frame's settings, kept to paste (FR-ROLL-01). */
  copySettings(): Promise<void>;
  /** Paste onto the active frame: these groups, or the last ones (FR-ROLL-02). */
  pasteSettings(groups?: PasteGroup[]): Promise<void>;
  /** Paste, choosing what: the dialog, on the last choice. */
  openPaste(): void;
  togglePasteGroup(group: PasteGroup): void;
}

/** What copy and paste need from the app store they live in. */
export interface ClipboardHost
  extends
    SliceHost<ClipboardState & SelectionState & { active: number }, Partial<ClipboardState>>,
    OverlayHost<'paste', Partial<ClipboardState>> {
  /** The active frame's ID. */
  frame(): FrameId | undefined;
}

const clipboard = () => useData.getState().clipboard;

export function clipboardActions(host: ClipboardHost): ClipboardActions {
  return {
    async copySettings() {
      const frame = host.frame();
      if (!frame || !(await host.send({ type: 'copySettings', frame }))) return;
      const index = clipboard()?.index ?? host.state().active + 1;
      host.toast(copiedText(index, clipboardLabel('paste'), keyLabel('frame.pasteChoose')));
    },
    async pasteSettings(groups) {
      const frame = host.frame();
      const copied = clipboard();
      if (!copied) {
        host.close();
        host.toast(errorText({ type: 'nothingCopied' }) ?? '');
        return;
      }
      const chosen = groups ?? copied.groups;
      if (!chosen.length) {
        host.toast('Nothing chosen to paste');
        return;
      }
      // Onto every selected frame (FR-ROLL-03).
      const frames = selectedFrames(host.state());
      if (!frame || !(await host.send({ type: 'paste', frames, groups: chosen }))) return;
      host.close();
      const [lo, hi] = selectedRange(host.state());
      host.toast(pastedText(lo + 1, chosen, hi + 1));
    },
    openPaste() {
      host.open('paste', { pasteChoice: clipboard()?.groups ?? [...PASTE_ALL] });
    },
    togglePasteGroup(group) {
      const choice = host.state().pasteChoice ?? [];
      host.set({ pasteChoice: choice.includes(group) ? choice.filter((g) => g !== group) : [...choice, group] });
    },
  };
}
