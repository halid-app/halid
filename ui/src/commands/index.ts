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

/** Put together on first use, when every module has loaded: the palette's commands and its list import each other. */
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

export type ArgsOf<C extends CommandId> = Parameters<Commands[C]['run']>[0];

export type ArgsTuple<C extends CommandId> = undefined extends ArgsOf<C> ? [args?: ArgsOf<C>] : [args: ArgsOf<C>];

/** A command, or one invocation of it with arguments (e.g. one Edit tab). */
export type CommandRef = CommandId | { command: CommandId; args?: unknown };

export const invocation = <C extends CommandId>(command: C, ...args: ArgsTuple<C>): CommandRef => ({
  command,
  args: args[0],
});

const spec = (id: CommandId) => (commands ??= table())[id] as CommandSpec<unknown>;

const run = (id: string, args?: unknown) => execute(id as CommandId, args);

export function isEnabled(id: CommandId, args?: unknown) {
  const cmd = spec(id);
  if (useApp.getState().failure && !cmd.whileFailed) return false;
  return cmd.enabled?.(args) ?? true;
}

/** False when disabled, or when it lets the browser handle the key too ('pass'). */
function execute(id: CommandId, args: unknown, repeat = false): boolean {
  if (!isEnabled(id, args)) return false;
  return spec(id).run(args, { run, repeat }) !== 'pass';
}

export const runCommand = <C extends CommandId>(id: C, ...args: ArgsTuple<C>) => execute(id, args[0]);

export const runFromKey = (id: CommandId, args: unknown, repeat: boolean) => execute(id, args, repeat);

export const runRef = (ref: CommandRef) =>
  typeof ref === 'string' ? execute(ref, undefined) : execute(ref.command, ref.args);

export const commandIds = () => Object.keys((commands ??= table())) as CommandId[];

export const commandTitle = (id: CommandId) => spec(id).title;
export const commandKeywords = (id: CommandId) => spec(id).keywords ?? [];
export const releaseOf = (id: CommandId) => spec(id).release;

export type { CommandSpec };
