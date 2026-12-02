// Without its scrollbars; where nothing is laid out (jsdom), the window's.
import { useLayoutEffect, useState } from 'react';

export interface Size {
  width: number;
  height: number;
}

const windowSize = (): Size => ({ width: window.innerWidth, height: window.innerHeight });

const sizeOf = (el: HTMLElement): Size =>
  el.clientWidth || el.clientHeight ? { width: el.clientWidth, height: el.clientHeight } : windowSize();

/** `el`'s size once it's laid out, null before: what's sized from it isn't drawn, or asked for, at a size it won't have. */
export function useLaidOutSize(el: HTMLElement | null): Size | null {
  const [size, setSize] = useState<Size | null>(null);
  useLayoutEffect(() => {
    if (!el) return;
    const update = () =>
      setSize((was) => {
        const now = sizeOf(el);
        return was && now.width === was.width && now.height === was.height ? was : now;
      });
    update();
    if (typeof ResizeObserver === 'undefined') {
      window.addEventListener('resize', update);
      return () => window.removeEventListener('resize', update);
    }
    const observer = new ResizeObserver(update);
    observer.observe(el);
    return () => observer.disconnect();
  }, [el]);
  return size;
}

/** `el`'s size, the window's until it's laid out: pass it the element a callback ref keeps in state. */
export const useInnerSize = (el: HTMLElement | null): Size => useLaidOutSize(el) ?? windowSize();
