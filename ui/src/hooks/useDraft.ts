import { useState, type ChangeEvent } from 'react';

/** Shows what was typed until blur, so no keystroke is lost to the round trip and a refused value can be typed on. */
export function useDraft(value: string, commit: (text: string) => void) {
  const [draft, setDraft] = useState<string | null>(null);
  /** Set the text as if typed: a suggestion taken, say. */
  const setText = (text: string) => {
    setDraft(text);
    commit(text);
  };
  return {
    field: {
      value: draft ?? value,
      onChange: (e: ChangeEvent<HTMLInputElement | HTMLTextAreaElement>) => setText(e.target.value),
      onBlur: () => setDraft(null),
    },
    setText,
  };
}
