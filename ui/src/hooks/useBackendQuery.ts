import { useEffect, useEffectEvent, useState } from 'react';
import { backend, CommandFailure } from '../backend';
import type { CommandError, Reply, Request } from '../backend/contract.gen';

/** The backend's answer to a query, as read. */
export interface Answer<T> {
  value: T;
  /** It answers the query as it is now: false while a changed one's answer hasn't come. */
  current: boolean;
}

/**
 * Asks the backend `request`, again whenever it changes (compared by its
 * JSON; nothing is asked while it's null), and keeps the answer as `read`
 * reads it, a refusal as `refused` does when given. An answer that comes
 * once the request has changed is dropped.
 */
export function useBackendQuery<T>(
  request: Request | null,
  read: (reply: Reply) => T | undefined,
  refused?: (error: CommandError) => T,
): Answer<T> | null {
  const key = request && JSON.stringify(request);
  const [answer, setAnswer] = useState<{ key: string; value: T } | null>(null);
  const ask = useEffectEvent((to: Request) => backend().call(to));
  const answered = useEffectEvent((to: string, reply: Reply) => {
    const value = read(reply);
    if (value !== undefined) setAnswer({ key: to, value });
  });
  const failed = useEffectEvent((to: string, e: unknown, live: boolean) => {
    if (!(e instanceof CommandFailure) || !refused) throw e;
    if (live) setAnswer({ key: to, value: refused(e.error) });
  });
  useEffect(() => {
    if (!key) return;
    let live = true;
    void ask(JSON.parse(key) as Request).then(
      (reply) => live && answered(key, reply),
      (e: unknown) => failed(key, e, live),
    );
    return () => {
      live = false;
    };
  }, [key]);
  return answer && { value: answer.value, current: answer.key === key };
}
