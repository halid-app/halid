// The key dispatcher: turns key events into commands. Everything it knows
// about specific keys comes from the key map; it only implements the
// mechanisms: scope lookup, key sequences (`g g`), hold keys (`\`), and
// letting the browser keep keys a command passes on.
import { isEnabled, releaseOf, runFromKey, type CommandId } from '../commands';
import { useApp } from '../store/app';
import { handOver } from './capture';
import { chordFromEvent, sameChord, type Chord } from './chord';
import { activeKeymap, type Binding } from './keymap';
import { activeScopes, type Scope } from './scopes';

/** How long a key sequence waits for its next key. */
const SEQUENCE_MS = 500;

let pending: { chords: Chord[]; at: number } | null = null;
/** Keys held down that run a command on release, by `KeyboardEvent.code`. */
const held = new Map<string, CommandId>();

const matches = (b: Binding, seq: Chord[]) =>
  b.keys.length === seq.length && b.keys.every((c, i) => sameChord(c, seq[i]));
const extends_ = (b: Binding, seq: Chord[]) =>
  b.keys.length > seq.length && seq.every((c, i) => sameChord(c, b.keys[i]));

type Resolution = { kind: 'run'; binding: Binding } | { kind: 'prefix' } | null;

/** The first scope that binds these keys decides: an enabled binding runs, a longer binding waits. */
export function resolve(seq: Chord[], scopes: readonly Scope[]): Resolution {
  for (const scope of scopes) {
    const inScope = activeKeymap().filter((b) => b.scope === scope);
    const hit = inScope.find((b) => matches(b, seq) && isEnabled(b.command, b.args));
    if (hit) return { kind: 'run', binding: hit };
    if (inScope.some((b) => extends_(b, seq))) return { kind: 'prefix' };
  }
  return null;
}

export function onKeyDown(e: KeyboardEvent) {
  // An input method's key (FR-KEY-05). WebKit sends the ↵ that confirms a word after the composition ends: only its keyCode says so.
  if (e.isComposing || e.keyCode === 229) return;
  const chord = chordFromEvent(e);
  if (!chord) return;
  if (handOver(chord)) {
    e.preventDefault();
    return;
  }
  const scopes = activeScopes(e.target, useApp.getState());
  const now = Date.now();
  const continuing = pending && now - pending.at < SEQUENCE_MS ? pending.chords : [];
  let res = resolve([...continuing, chord], scopes);
  // A broken sequence starts over from this key.
  if (!res && continuing.length) res = resolve([chord], scopes);
  if (!res) {
    pending = null;
    return;
  }
  if (res.kind === 'prefix') {
    pending = { chords: [...continuing, chord], at: now };
    e.preventDefault();
    return;
  }
  pending = null;
  const { command, args } = res.binding;
  if (!runFromKey(command, args, e.repeat)) return; // passed on: the browser handles the key
  e.preventDefault();
  if (releaseOf(command)) held.set(e.code, command);
}

export function onKeyUp(e: KeyboardEvent) {
  const command = held.get(e.code);
  if (!command) return;
  held.delete(e.code);
  releaseOf(command)?.();
}

/** Losing focus releases every held key. */
export function onBlur() {
  for (const command of held.values()) releaseOf(command)?.();
  held.clear();
  pending = null;
}

export function listenForKeys(target: Window = window) {
  target.addEventListener('keydown', onKeyDown);
  target.addEventListener('keyup', onKeyUp);
  target.addEventListener('blur', onBlur);
  return () => {
    target.removeEventListener('keydown', onKeyDown);
    target.removeEventListener('keyup', onKeyUp);
    target.removeEventListener('blur', onBlur);
  };
}
