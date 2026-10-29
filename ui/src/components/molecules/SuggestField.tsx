import { offered } from '../../domain/suggest';
import { cn } from '../../lib/cn';
import { useApp } from '../../store/app';
import { TextField } from '../atoms';

interface SuggestFieldProps {
  /** Which field it is, for its list: "imp.camera", "roll.lens" … */
  field: string;
  value: string;
  /** The text typed, or a suggestion taken. */
  onText(text: string): void;
  onBlur?(): void;
  /** What it may offer, most likely first: the library's earlier values (domain/suggest.ts). */
  options: readonly string[];
  'aria-label'?: string;
}

/**
 * A text field that offers what the library already has (FR-LIB-06): while
 * it has focus, the earlier values that contain what's typed, most recent
 * first. ↑ ↓ choose one, ↵ takes it, Esc closes the list; anything else can
 * still be typed.
 */
export function SuggestField({ field, value, onText, onBlur, options, ...rest }: SuggestFieldProps) {
  const list = useApp((s) => (s.suggest?.field === field ? s.suggest : null));
  const { showSuggestions, hideSuggestions, takeSuggestion } = useApp.getState();
  const offer = (text: string) => showSuggestions(field, offered(options, text), onText);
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
        <div
          data-component="Suggestions"
          role="listbox"
          className="absolute inset-x-0 top-[34px] z-10 flex flex-col rounded-control border border-line-strong bg-raised py-1 shadow-lg"
        >
          {list.items.map((item, i) => (
            <button
              key={item}
              type="button"
              role="option"
              aria-selected={i === list.hi}
              tabIndex={-1}
              // The field keeps its focus.
              onMouseDown={(e) => e.preventDefault()}
              onClick={() => takeSuggestion(item)}
              className={cn(
                'flex h-[26px] items-center gap-2 px-2 text-left',
                i === list.hi ? 'bg-selected' : 'hover:bg-hover',
              )}
            >
              <span className="w-2 font-mono text-[10px] text-accent">{i === list.hi ? '▸' : ''}</span>
              <span className="min-w-0 flex-1 truncate text-[12.5px] text-fg">{item}</span>
            </button>
          ))}
        </div>
      )}
    </div>
  );
}
