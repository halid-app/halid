import { useState, type ChangeEvent } from 'react';

/**
 * A text field over backend data. Each change is sent at once, but the
 * field shows what was typed until it loses focus, so a keystroke is never
 * lost to the round trip, and a value the backend refuses (an empty name, a
 * half-typed date) can still be typed through. On blur it shows the
 * backend's value again.
 */
export function useDraft(value: string, commit: (text: string) => void) {
  const [draft, setDraft] = useState<string | null>(null);
  /** Set the text as if typed: a suggestion taken, say. */
  const setText = (text: string) => {
    setDraft(text);
    commit(text);
  };
  return {
    /** The field's own props. */
    field: {
      value: draft ?? value,
      onChange: (e: ChangeEvent<HTMLInputElement | HTMLTextAreaElement>) => setText(e.target.value),
      onBlur: () => setDraft(null),
    },
    setText,
  };
}
