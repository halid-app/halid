import { Fragment } from 'react';
import type { Keyed } from '../keys/describe';
import { KeyCap } from './KeyCap';

/** Keys in a sentence or a label as keycaps, so "S picks the other side" reads as a key, not a typo. */
export function KeyText({ text }: { text: string | Keyed }) {
  if (typeof text === 'string') return text;
  return text.map((part, i) => (
    <Fragment key={i}>{typeof part === 'string' ? part : part.key && <KeyCap>{part.key}</KeyCap>}</Fragment>
  ));
}
