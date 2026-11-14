// The command registry: every user action in one table.
import { appCommands } from './app';
import { controlCommands } from './controls';
import type { CommandSpec } from './define';
import { frameCommands } from './frame';
import { helpCommands } from './help';
import { libraryCommands } from './library';
import { paletteCommands } from './palette';
import { pickerCommands } from './pickers';
import { namedCommands } from './named';
import { prefsCommands } from './prefs';
import { presetCommands } from './presets';
import { recipeCommands } from './recipes';
import { updateCommands } from './updates';
import { rollCommands } from './roll';
import { setupCommands } from './setups';
import { modeCommands } from './mode';
import { viewCommands } from './view';
import { useApp } from '../store/app';

/**
 * Every command, put together on first use: by then every module has
 * loaded, whichever imported which first (the palette's commands and its
 * list import each other).
 */
const table = () => ({
  ...appCommands,
  ...frameCommands,
  ...viewCommands,
  ...libraryCommands,
  ...rollCommands,
  ...setupCommands,
  ...namedCommands,
  ...recipeCommands,
  ...presetCommands,
  ...updateCommands,
  ...pickerCommands,
  ...paletteCommands,
  ...prefsCommands,
  ...helpCommands,
  ...controlCommands,
  ...modeCommands,
});
type Commands = ReturnType<typeof table>;
let commands: Commands | null = null;

export type CommandId = keyof Commands;

/** A command's argument type (`undefined` for commands without arguments). */
export type ArgsOf<C extends CommandId> = Parameters<Commands[C]['run']>[0];

/** Argument list for a typed call: nothing, optional or required, per command. */
export type ArgsTuple<C extends CommandId> = undefined extends ArgsOf<C> ? [args?: ArgsOf<C>] : [args: ArgsOf<C>];

/** A command, or one invocation of it with arguments (e.g. one Edit tab). */
export type CommandRef = CommandId | { command: CommandId; args?: unknown };

/** A typed invocation: `invocation('edit.tab', { tab: 'Levels' })`. */
export const invocation = <C extends CommandId>(command: C, ...args: ArgsTuple<C>): CommandRef => ({
  command,
  args: args[0],
});

const spec = (id: CommandId) => (commands ??= table())[id] as CommandSpec<unknown>;

const run = (id: string, args?: unknown) => execute(id as CommandId, args);

/** Whether a command runs now: not while a failure takes the window, unless it's one the failure offers. */
export function isEnabled(id: CommandId, args?: unknown) {
  const cmd = spec(id);
  if (useApp.getState().failure && !cmd.whileFailed) return false;
  return cmd.enabled?.(args) ?? true;
}

/**
 * Run a command. Returns false when it is disabled, or when it asked to let
 * the browser handle the key too ('pass').
 */
function execute(id: CommandId, args: unknown, repeat = false): boolean {
  if (!isEnabled(id, args)) return false;
  return spec(id).run(args, { run, repeat }) !== 'pass';
}

export const runCommand = <C extends CommandId>(id: C, ...args: ArgsTuple<C>) => execute(id, args[0]);

/** A command a key ran: `repeat` when the key is held down. */
export const runFromKey = (id: CommandId, args: unknown, repeat: boolean) => execute(id, args, repeat);

export const runRef = (ref: CommandRef) =>
  typeof ref === 'string' ? execute(ref, undefined) : execute(ref.command, ref.args);

export const commandTitle = (id: CommandId) => spec(id).title;
export const releaseOf = (id: CommandId) => spec(id).release;

export type { CommandSpec };
