// An element's inner size (without its scrollbars), kept up to date. Where
// nothing is laid out (jsdom) it is the window's.
import { useLayoutEffect, useState } from 'react';

export interface Size {
  width: number;
  height: number;
}

const windowSize = (): Size => ({ width: window.innerWidth, height: window.innerHeight });

const sizeOf = (el: HTMLElement): Size =>
  el.clientWidth || el.clientHeight ? { width: el.clientWidth, height: el.clientHeight } : windowSize();

/** `el`'s size: pass it the element a callback ref keeps in state. */
export function useInnerSize(el: HTMLElement | null): Size {
  const [size, setSize] = useState(windowSize);
  useLayoutEffect(() => {
    if (!el) return;
    const update = () =>
      setSize((was) => {
        const now = sizeOf(el);
        return now.width === was.width && now.height === was.height ? was : now;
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
