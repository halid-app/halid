import { useEffect, useState } from 'react';

/** How long a frame or a view stays the same before the sharper renders come, in ms. */
export const SETTLE_MS = 150;

/** `value` once it has stayed the same for `ms`: what a burst of changes settles on. */
export function useSettled<T>(value: T, ms: number): T {
  const [settled, setSettled] = useState(value);
  useEffect(() => {
    const t = setTimeout(() => setSettled(value), ms);
    return () => clearTimeout(t);
  }, [value, ms]);
  return settled;
}
