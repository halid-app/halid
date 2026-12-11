// What every slice of the app store gets from it (store/app.ts builds it once).
import type { Command, Reply } from '../backend/contract.gen';
import type { Messages } from './messages';

/** Resolves once the data has caught up, or with null once the status line says why the backend refused it, in `messages`' words. */
export type Send = (command: Command, messages?: Messages) => Promise<Reply | null>;

/** What a slice needs from the app store it lives in: the state it reads (`S`), and what it changes (`P`). */
export interface SliceHost<S, P = Partial<S>> {
  state(): S;
  set(p: P): void;
  send: Send;
  say(msg: string): void;
}
