import { PRESET_NAMES } from '../../domain/controls';
import { overridesText } from '../../keys/remap';
import { useApp } from '../../store/app';
import { preferences, useData } from '../../store/data';
import { cancel, ConfirmDialog, ConfirmNote } from '../app/ConfirmDialog';

const changes = (n: number) => `${n} change${n === 1 ? '' : 's'}`;

/** "1 change goes", "3 changes go". */
const say = (n: number, one: string, many: string) => `${changes(n)} ${n === 1 ? one : many}`;

/** Asked over Keys before a change to every key at once: all back to the preset, or a key map imported (FR-KEY-06). */
export function ReplaceKeysDialog() {
  const asked = useApp((s) => s.replacing);
  const overrides = useData((s) => s.keymap);
  const preset = useData((s) => preferences(s).keys);
  const lost = overrides.filter((o) => !asked?.next.includes(o)).length;
  const kept = overrides.filter((o) => o.preset !== preset).length;
  const other = PRESET_NAMES[preset === 'letters' ? 'numpad' : 'letters'];
  const ask = asked?.file
    ? {
        title: `Replace your key changes with ${asked.file}’s?`,
        text: `An import replaces every key you’ve changed, for Letters and Numpad alike: your ${say(lost, 'goes', 'go')}, and the file’s ${say(asked.next.length, 'comes', 'come')} in. Export yours first to keep them.`,
        label: `Replace ${changes(lost)}`,
      }
    : {
        title: `Put every key back to the ${PRESET_NAMES[preset]} preset?`,
        text: `Your ${say(lost, 'goes', 'go')} back to the ${PRESET_NAMES[preset]} preset’s keys.${kept ? ` Your ${say(kept, 'stays', 'stay')} for ${other}.` : ''}`,
        label: `Put back ${changes(lost)}`,
      };
  return (
    <ConfirmDialog
      overlay="replaceKeys"
      when={!!asked}
      title={ask.title}
      text={ask.text}
      width="w-140"
      component="ReplaceKeysDialog"
      actions={[cancel(), { label: ask.label, command: 'keymap.replace', primary: true, variant: 'confirm' }]}
    >
      {!!asked?.skipped.length && (
        <ConfirmNote>
          Left out, as this version lacks the action or its key is taken: {overridesText(asked.skipped)}.
        </ConfirmNote>
      )}
    </ConfirmDialog>
  );
}
