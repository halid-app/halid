import { useSyncExternalStore } from 'react';

const subscribe = (cb: () => void) => {
  window.addEventListener('resize', cb);
  return () => window.removeEventListener('resize', cb);
};
let cached = { w: 0, h: 0 };
const snapshot = () => {
  if (cached.w !== window.innerWidth || cached.h !== window.innerHeight)
    cached = { w: window.innerWidth, h: window.innerHeight };
  return cached;
};

export const useWindowSize = () => useSyncExternalStore(subscribe, snapshot, snapshot);
