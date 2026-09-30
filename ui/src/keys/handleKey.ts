// The one global key dispatcher (SPEC §9.3): keydown → context → action.
// Behaviour follows the v3 prototype's key handling exactly.
import { DETAIL_TABS } from '../domain/types';
import { curFrames, libList, useApp } from '../store/app';
import { focusById, IDS } from '../store/dom';
import { COARSE_FACTOR, CORRECTION_KEYS } from './keymap';

const DIALOG = '[data-dlg]';
const OWN_KEYS =
  '[data-component="Dialog"],[data-component="ShortcutSheet"],[data-component="CommandPalette"],[data-component="DatePicker"]';
const SLEEVE_MIN = 340;
const SLEEVE_GAP = 28;

let lastG = 0;

const isTextEntry = (t: EventTarget | null): t is HTMLElement =>
  t instanceof HTMLElement &&
  (t.tagName === 'INPUT' || t.tagName === 'TEXTAREA' || t.tagName === 'SELECT' || t.isContentEditable);

export function handleKeyDown(e: KeyboardEvent) {
  const t = e.target;
  const s = useApp.getState();

  // Text fields own their keys; Esc just leaves the field.
  if (isTextEntry(t)) {
    if (e.key === 'Escape') t.blur();
    return;
  }
  // A focused button (reached with Tab) keeps its own Enter/Space, inside
  // dialogs, pickers and the palette, or anywhere when no dialog is open.
  if (t instanceof HTMLButtonElement && (e.key === 'Enter' || e.code === 'Space') && t.matches(':focus-visible')) {
    if (!s.overlay || t.closest(OWN_KEYS)) return;
  }
  if (s.overlay) {
    const dlg = document.querySelector(DIALOG);
    const inside = !!dlg && t instanceof Node && dlg.contains(t);
    // The dialog traps Tab itself (Radix focus scope).
    if (e.key === 'Tab') return;
    if (e.code === 'Space' && !inside) {
      e.preventDefault();
      return;
    }
    if (e.code === 'Space' && inside && t instanceof HTMLButtonElement) return;
  }

  const k = e.key;
  const code = e.code;
  const ctrl = e.ctrlKey || e.metaKey;
  let handled = true;

  if (k === ':' || (ctrl && code === 'KeyK')) s.openPalette();
  else if (k === '?') s.setOverlay(s.overlay === 'keys' ? null : 'keys');
  else if (k === 'Escape') {
    if (s.palette.open) s.closePalette();
    else if (s.overlay) s.setOverlay(null);
    else if (s.sleeveOpen) s.closeSleeve();
    else if (!s.goPrev()) handled = false;
  } else if (ctrl && code === 'BracketLeft') s.back();
  else if (ctrl && code === 'KeyL') s.goLibrary();
  else if (ctrl && code === 'KeyE') s.openExport();
  else if (ctrl && code === 'KeyI') {
    if (s.screen === 'roll') s.goImport('existing', s.rollId);
    else s.goImport();
  } else if (ctrl && code === 'KeyZ') s.undo();
  else if (ctrl && code === 'KeyF' && s.screen === 'library') focusById(IDS.librarySearch);
  else if (s.sleeveOpen && !s.overlay) handled = sleeveKey(k, code, ctrl);
  else if (s.overlay === 'export') {
    if (k === 'Enter') s.doExport(false);
    else if (code === 'KeyA') s.doExport(true);
    else handled = false;
  } else if (s.overlay === 'remove') {
    if (k === 'Enter') s.removeCur();
    else handled = false;
  } else if (s.overlay === 'delVar') {
    if (k === 'Enter') s.delVar();
    else handled = false;
  } else if (s.overlay) handled = false;
  else if (s.screen === 'scan' || s.screen === 'detail') handled = scanKey(e, k, code, ctrl);
  else if (s.screen === 'library') handled = libraryKey(k, code);
  else if (s.screen === 'roll') handled = rollKey(k, code, ctrl);
  else if (s.screen === 'import') handled = importKey(k, code);
  else handled = false;

  if (handled) e.preventDefault();
}

export function handleKeyUp(e: KeyboardEvent) {
  const s = useApp.getState();
  if (s.overlay && e.code === 'Space') {
    const dlg = document.querySelector(DIALOG);
    if (!(dlg && e.target instanceof Node && dlg.contains(e.target))) e.preventDefault();
  }
  if (e.code === 'Backslash') s.setBefore(false);
}

function sleeveKey(k: string, code: string, ctrl: boolean) {
  const s = useApp.getState();
  const lib = libList(s);
  const i = lib.findIndex((x) => x.id === s.sleeveOpen);
  if (k === 'Enter' && s.sleeveOpen) s.openScan(s.sleeveOpen);
  else if (code === 'KeyE' && !ctrl && s.sleeveOpen) s.openRoll(s.sleeveOpen);
  else if (['ArrowLeft', 'ArrowRight', 'KeyH', 'KeyL', 'KeyJ', 'KeyK'].includes(code) && i >= 0) {
    const back = code === 'ArrowLeft' || code === 'KeyH' || code === 'KeyK';
    const j = Math.max(0, Math.min(lib.length - 1, i + (back ? -1 : 1)));
    s.openSleeve(lib[j].id, j);
  } else return false;
  return true;
}

function libraryKey(k: string, code: string) {
  const s = useApp.getState();
  if (k === '/') {
    focusById(IDS.librarySearch);
    return true;
  }
  const lib = libList(s);
  const n = lib.length;
  if (!n) return false;
  const sleeve = s.libView === 'sleeve';
  const cols = sleeve ? Math.max(1, Math.floor((window.innerWidth - 48 + SLEEVE_GAP) / (SLEEVE_MIN + SLEEVE_GAP))) : 1;
  const select = (i: number) => s.setLibSel(Math.max(0, Math.min(n - 1, i)));
  const up = code === 'ArrowUp' || code === 'KeyK';
  const down = code === 'ArrowDown' || code === 'KeyJ';
  const left = code === 'ArrowLeft' || code === 'KeyH';
  const right = code === 'ArrowRight' || code === 'KeyL';
  const cur = lib[Math.min(s.libSel, n - 1)];
  if (k === 'G') select(n - 1);
  else if (k === 'g') {
    // gg: first roll.
    const now = Date.now();
    if (now - lastG < 500) select(0);
    lastG = now;
  } else if (up || down) select(s.libSel + (up ? -1 : 1) * cols);
  else if (left || right) {
    if (sleeve) select(s.libSel + (left ? -1 : 1));
    else document.querySelector(`[data-strip="${cur.id}"]`)?.scrollBy({ left: left ? -420 : 420 });
  } else if (code === 'KeyV') s.setLibView(sleeve ? 'strips' : 'sleeve');
  else if (k === 'Enter') s.openRoll(cur.id);
  else if (code === 'KeyO') s.openScan(cur.id);
  else if (code === 'Space') s.openSleeve(cur.id);
  else return false;
  return true;
}

function rollKey(k: string, code: string, ctrl: boolean) {
  const s = useApp.getState();
  if (code === 'ArrowUp' || code === 'KeyK') s.moveRow(-1);
  else if (code === 'ArrowDown' || code === 'KeyJ') s.moveRow(1);
  else if (k === 'Enter' || code === 'KeyO') s.openSelVariant();
  else if (code === 'KeyP') s.setPick();
  else if (ctrl && code === 'KeyD') s.newVariant();
  else if (code === 'Backspace' || code === 'Delete') s.askDelVar();
  else if ((code === 'KeyI' || code === 'KeyE') && !ctrl) focusById(IDS.rollName);
  else return false;
  return true;
}

function importKey(k: string, code: string) {
  const s = useApp.getState();
  const im = s.imp;
  const up = code === 'ArrowUp' || code === 'KeyK';
  const down = code === 'ArrowDown' || code === 'KeyJ';
  if (k === 'Enter') s.impNext();
  else if (code === 'Backspace' && im.step > 0 && im.step < 4) s.impPrev();
  else if ((up || down) && im.step === 1) s.impSet({ mode: im.mode === 'new' ? 'existing' : 'new' });
  else if ((up || down) && im.step === 3) {
    const o = ['auto', 'pick', 'none'] as const;
    s.impSet({ flat: o[(o.indexOf(im.flat) + (up ? 2 : 1)) % 3] });
  } else return false;
  return true;
}

function scanKey(e: KeyboardEvent, k: string, code: string, ctrl: boolean) {
  const s = useApp.getState();
  const shift = e.shiftKey;
  if (code === 'KeyB' && !ctrl) {
    s.cycleSurround();
    return true;
  }
  if (s.screen === 'detail' && /^Digit[1-9]$/.test(code) && !ctrl) {
    s.setDetailTab(DETAIL_TABS[Number(code.slice(5)) - 1]);
    return true;
  }
  const correction = CORRECTION_KEYS[code];
  if (s.screen === 'scan' && !ctrl) {
    if (code === 'KeyH') s.go(s.active - 1);
    else if (code === 'KeyL') s.go(s.active + 1);
    else if (code === 'KeyK') s.strip(-1);
    else if (code === 'KeyJ') s.strip(1);
    else if (code === 'KeyV') s.cycleReviewMode();
    // Review never edits: the correction keys point to Edit instead.
    else if (correction) s.toast(`Review — press Z to edit frame ${s.active + 1}`);
    else return scanCommon(k, code, ctrl, shift);
    return true;
  }
  if (!ctrl && correction) {
    s.step(correction[0], correction[1] * (shift ? COARSE_FACTOR : 1));
    return true;
  }
  return scanCommon(k, code, ctrl, shift);
}

function scanCommon(k: string, code: string, ctrl: boolean, shift: boolean) {
  const s = useApp.getState();
  const n = curFrames(s).length;
  if (code === 'Backspace') s.reset();
  else if (k === 'Enter') {
    if (ctrl && shift) s.applyRemaining();
    else if (shift && s.screen === 'scan') s.acceptStrip();
    else s.accept();
  } else if (code === 'Space') s.toggleAccept();
  else if (code === 'Equal' && !ctrl) s.copyPrev();
  else if (code === 'KeyX') s.skip();
  else if (code === 'ArrowLeft') s.go(s.active - 1);
  else if (code === 'ArrowRight') s.go(s.active + 1);
  else if (code === 'Home') s.go(0);
  else if (code === 'End') s.go(n - 1);
  else if (s.screen === 'scan' && (code === 'ArrowUp' || code === 'PageUp')) s.strip(-1);
  else if (s.screen === 'scan' && (code === 'ArrowDown' || code === 'PageDown')) s.strip(1);
  else if (code === 'KeyZ' && !ctrl) s.toggleEdit();
  else if (code === 'Backslash') s.setBefore(true);
  else return false;
  return true;
}
