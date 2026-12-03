import { useEffect, type FocusEvent, type MouseEvent } from 'react';
import { useApp } from '../../store/app';
import { hideFocusTip, hideTip, showTip, useTip } from '../../store/tip';
import { ExportIndicator } from '../export/ExportIndicator';

/** Cut off, a message shows whole as a tip, on focus as on hover. */
function tipIfCut(e: FocusEvent<HTMLElement> | MouseEvent<HTMLElement>) {
  const el = e.currentTarget;
  if (el.scrollWidth <= el.clientWidth) return;
  const r = el.getBoundingClientRect();
  showTip({ text: el.textContent ?? '', at: { left: r.left, top: r.top, bottom: r.bottom } });
}

/** The key-hint line's end (SPEC §10): the last message, then the exports. */
export function StatusLine() {
  const text = useApp((s) => s.toastMsg);
  const focusTip = useTip((s) => s.focusTip);
  // A row taken away with focus in it (a dialog closed) sends no blur.
  useEffect(() => {
    if (!focusTip) return;
    const left = (e: globalThis.FocusEvent) =>
      (e.target instanceof Node && focusTip.on.contains(e.target)) || hideFocusTip();
    document.addEventListener('focusin', left);
    return () => document.removeEventListener('focusin', left);
  }, [focusTip]);
  const overlay = useApp((s) => s.overlay);
  // Gone with its row: checked once React has removed it, and again when a dialog opens or closes.
  useEffect(() => {
    if (focusTip && !focusTip.on.isConnected) hideFocusTip();
  }, [focusTip, overlay]);
  const tip = focusTip?.on.isConnected ? focusTip.text : null;
  return (
    <>
      <div data-component="StatusLine" role="status" className="flex min-w-1/4 flex-1 basis-0 justify-end">
        {/* Above the dialogs' backdrop: what a dialog says is read here too. */}
        {/* A button so Tab reaches it: it does nothing but show the message whole. */}
        {tip ? (
          <span
            data-component="FocusTip"
            className="relative z-55 line-clamp-2 min-w-0 rounded-control bg-app px-1.5 text-micro leading-tight whitespace-normal text-fg-secondary"
          >
            {tip}
          </span>
        ) : (
          text && (
            <button
              type="button"
              onFocus={tipIfCut}
              onBlur={hideTip}
              onMouseEnter={tipIfCut}
              onMouseLeave={hideTip}
              className="relative z-55 min-w-0 cursor-default truncate rounded-control bg-app px-1.5 text-meta leading-6 text-fg"
            >
              {text}
            </button>
          )
        )}
      </div>
      <ExportIndicator />
    </>
  );
}
