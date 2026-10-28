// What every slice of the app store gets from it (store/app.ts builds it
// once): its state and a way to change it, the backend, and the toast.
import type { Reply, Request } from '../backend/contract.gen';
import type { Messages } from './messages';

/**
 * Send the backend a command: its reply once the data has caught up, or
 * null after the toast has said why the backend refused it (in `messages`'
 * words, where they have some).
 */
export type Send = (command: Request, messages?: Messages) => Promise<Reply | null>;

/** What a slice needs from the app store it lives in: the state it reads (`S`), and what it changes (`P`). */
export interface SliceHost<S, P = Partial<S>> {
  state(): S;
  set(p: P): void;
  send: Send;
  toast(msg: string): void;
}
