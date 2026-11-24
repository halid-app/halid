// A command is one user action with a stable id, e.g. `frame.accept`.
// Keys, the command palette, key-hint clicks and the buttons that show a key
// all run commands, so a key and its button can't drift apart. SPEC §7, §9.3.

/** Handed to every command, so commands can run other commands without importing the registry. */
export interface CommandContext {
  run(id: string, args?: unknown): boolean;
  /** Run by a key held down (its auto-repeat). */
  repeat?: boolean;
}

export interface CommandSpec<A = void> {
  title: string;
  /**
   * Whether the command can run now: there's something for it to act on.
   * Never where it applies: that's the scope of its keys, in the key map
   * (keys/scopes.ts). A key bound to a command that can't run keeps the
   * key: nothing happens, and outer scopes don't get it.
   */
  enabled?: (args: A) => boolean;
  /**
   * Runs while a failure takes the window (NFR-REL-03). Every other command
   * waits: its keys, menu items and clipboard events leave the page under
   * the failure alone.
   */
  whileFailed?: true;
  /** Return 'pass' to let the browser handle the key as well (Tab, focused buttons). */
  run: (args: A, ctx: CommandContext) => void | 'pass';
  /** For hold keys: called when the key is released. */
  release?: () => void;
}

/** Declare a group of commands; keeps each command's argument type. */
export const defineCommands = <M extends Record<string, CommandSpec<never>>>(commands: M): M => commands;
