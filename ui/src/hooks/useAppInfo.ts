import { useEffect, useState } from 'react';
import { backend } from '../backend';
import type { AppInfo } from '../backend/client';

/** The app's version and OS, once the platform has said: asked when `open` first turns true. */
export function useAppInfo(open: boolean): AppInfo | null {
  const [info, setInfo] = useState<AppInfo | null>(null);
  useEffect(() => {
    if (open && !info) void backend().platform.appInfo().then(setInfo);
  }, [open, info]);
  return info;
}
