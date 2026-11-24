import type { NameField, RollId } from '../../backend/contract.gen';
import { useApp } from '../../store/app';
import { TextField, CompletionList } from '../../ui';

interface SuggestFieldProps {
  /** Which field it is, for its list: "imp.camera", "roll.lens" … */
  field: string;
  value: string;
  /** The text typed, or a suggestion taken. */
  onText(text: string): void;
  onBlur?(): void;
  /** The names it offers: the library's cameras, or its lenses. */
  names: NameField;
  /** The roll being edited, whose own names it doesn't offer. */
  roll?: RollId;
  'aria-label'?: string;
}

/**
 * A text field that offers what the library already has (FR-LIB-06): while
 * it has focus, the earlier values that contain what's typed, most recent
 * first. ↑ ↓ choose one, ↵ takes it, Esc closes the list; anything else can
 * still be typed.
 */
export function SuggestField({ field, value, onText, onBlur, names, roll, ...rest }: SuggestFieldProps) {
  const list = useApp((s) => (s.suggest?.field === field ? s.suggest : null));
  const { offerSuggestions, hideSuggestions, takeSuggestion } = useApp.getState();
  const offer = (typed: string) => void offerSuggestions(field, { names, typed, roll: roll ?? null }, onText);
  return (
    <div className="relative min-w-0">
      <TextField
        value={value}
        data-key-scope={list ? 'suggestions' : undefined}
        aria-autocomplete="list"
        aria-expanded={!!list}
        autoComplete="off"
        spellCheck={false}
        onFocus={() => offer(value)}
        onChange={(e) => {
          onText(e.target.value);
          offer(e.target.value);
        }}
        onBlur={() => {
          hideSuggestions(field);
          onBlur?.();
        }}
        className="w-full"
        {...rest}
      />
      {list && (
        <CompletionList
          component="Suggestions"
          items={list.items}
          hi={list.hi}
          itemKey={(item) => item}
          onTake={takeSuggestion}
          className="top-[34px]"
        >
          {(item) => <span className="min-w-0 flex-1 truncate text-[12.5px] text-fg">{item}</span>}
        </CompletionList>
      )}
    </div>
  );
}
