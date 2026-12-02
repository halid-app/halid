// Keys, the palette, key-hint clicks and buttons all run commands, so a key and its button can't drift apart.

/** Handed to every command, so commands can run other commands without importing the registry. */
export interface CommandContext {
  run(id: string, args?: unknown): boolean;
  /** Run by a key held down (its auto-repeat). */
  repeat?: boolean;
}

export interface CommandSpec<A = void> {
  /** Its one name: the palette's, the menus', the shortcut sheet's. */
  title: string;
  /** Other words the palette finds it by. */
  keywords?: readonly string[];
  /** Whether it can run now, never where it applies: that's its keys' scope (keys/scopes.ts). */
  enabled?: (args: A) => boolean;
  /** Runs while a failure takes the window (NFR-REL-03); every other command waits. */
  whileFailed?: true;
  /** Return 'pass' to let the browser handle the key as well (Tab, focused buttons). */
  run: (args: A, ctx: CommandContext) => void | 'pass';
  /** For hold keys: called when the key is released. */
  release?: () => void;
}

/** Keeps each command's argument type. */
export const defineCommands = <M extends Record<string, CommandSpec<never>>>(commands: M): M => commands;
