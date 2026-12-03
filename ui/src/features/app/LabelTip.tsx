import { useEffect, useLayoutEffect, useRef, useState, type FocusEvent, type ReactNode } from 'react';
import { cn } from '../../lib/cn';
import { hideFocusTip, hideTip, showFocusTip, showTip, useTip } from '../../store/tip';

const showAt = (el: Element, text: string) => {
  const r = el.getBoundingClientRect();
  showTip({ text, at: { left: r.left, top: r.top, bottom: r.bottom } });
};

/** A button's tip: under it on hover; in the status line on focus from the keyboard, so Tab sees the next. */
export const tipOn = (tip: string | undefined) =>
  tip
    ? {
        onMouseEnter: (e: { currentTarget: HTMLElement }) => showAt(e.currentTarget, tip),
        onFocus: (e: FocusEvent<HTMLElement>) =>
          e.currentTarget.matches(':focus-visible') && showFocusTip({ text: tip, on: e.currentTarget }),
        onMouseLeave: hideTip,
        onBlur: hideFocusTip,
      }
    : {};

/** On a control's row: keyboard focus on the control says its label's tip in the status line. */
export const labelTipOnFocus = (tip: string | undefined) =>
  tip
    ? {
        onFocus: (e: FocusEvent<HTMLElement>) => {
          if (e.target instanceof Element && e.target.matches(':focus-visible'))
            showFocusTip({ text: tip, on: e.currentTarget });
        },
        onBlur: hideFocusTip,
      }
    : {};

/** Labels wrap; they are never cut off. */
export function LabelTip({ tip, children, className }: { tip?: string; children: ReactNode; className?: string }) {
  return (
    <span
      data-component="LabelTip"
      onMouseEnter={tip ? (e) => showAt(e.currentTarget, tip) : undefined}
      onMouseLeave={tip ? hideTip : undefined}
      className={cn(
        'leading-[1.3] break-words whitespace-normal',
        tip && 'cursor-help underline decoration-tooltip-underline decoration-dotted underline-offset-3',
        className,
      )}
    >
      {children}
    </span>
  );
}

const GAP = 6;
const MARGIN = 8;

/** The one tip on show: under its label, above it when there's no room, inside the window. */
export function InfoTipPopover() {
  const tip = useTip((s) => s.tip);
  const box = useRef<HTMLDivElement>(null);
  const [pos, setPos] = useState<{ left: number; top: number } | null>(null);
  // Any scroll closes it: the label has moved.
  useEffect(() => {
    if (!tip) return;
    window.addEventListener('scroll', hideTip, true);
    return () => window.removeEventListener('scroll', hideTip, true);
  }, [tip]);
  useLayoutEffect(() => {
    const el = box.current;
    if (!tip || !el) return setPos(null);
    const { width, height } = el.getBoundingClientRect();
    const below = tip.at.bottom + GAP;
    const top = below + height + MARGIN > window.innerHeight ? tip.at.top - GAP - height : below;
    const left = Math.max(MARGIN, Math.min(window.innerWidth - width - MARGIN, tip.at.left));
    setPos({ left, top: Math.max(MARGIN, top) });
  }, [tip]);
  if (!tip) return null;
  return (
    <div
      ref={box}
      data-component="InfoTipPopover"
      role="tooltip"
      className="pointer-events-none fixed z-[60] w-tooltip-w rounded-control border border-tooltip-border bg-tooltip-bg px-2.5 py-2 text-small leading-[1.45] text-fg"
      style={{
        left: pos?.left ?? tip.at.left,
        top: pos?.top ?? tip.at.bottom + GAP,
        visibility: pos ? 'visible' : 'hidden',
      }}
    >
      {tip.text}
    </div>
  );
}
