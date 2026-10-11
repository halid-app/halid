import { useLayoutEffect, useRef, useState } from 'react';
import type { TemplateError, TemplateProblem } from '../../backend/contract.gen';
import type { Row } from '../../controls/rows';
import { completion } from '../../domain/template';
import { TOKENS } from '../../domain/tokens';
import { cn } from '../../lib/cn';
import { useApp } from '../../store/app';
import { LabelTip } from './LabelTip';

const app = () => useApp.getState();

/** What's wrong with a template, in words (the core says which and where). */
export function problemText(p: TemplateProblem): string {
  switch (p.type) {
    case 'unknownToken':
      return `Unknown token {${p.name}}${p.suggestion ? ` — did you mean {${p.suggestion}}?` : ''}`;
    case 'unclosed':
      return 'A { is never closed';
    case 'strayClose':
      return 'A } has no {';
    case 'widthOnText':
      return `{${p.token}} is text: it takes no width`;
    case 'badWidth':
      return `{${p.token}} takes a width from 1 to 9, as {${p.token}:02}`;
    case 'empty':
      return 'The name comes out empty';
  }
}

/** v7's TemplateError: the tag, what's wrong, the template with the bad part underlined, and where. */
function ErrorNote({ error, text }: { error: TemplateError; text: string }) {
  const chars = [...text];
  const [a, b] = [error.start, Math.max(error.end, error.start + 1)];
  return (
    <div data-component="TemplateError" className="flex flex-col gap-1.5">
      <div className="flex flex-wrap items-baseline gap-2">
        <span className="rounded-badge bg-fg px-1.5 py-px font-mono text-[9.5px] font-semibold tracking-[.08em] text-app">
          NAME ERROR
        </span>
        <span className="text-small text-fg">{problemText(error.problem)}</span>
      </div>
      {chars.length > 0 && (
        <div className="font-mono text-[11.5px] text-fg-soft">
          {chars.slice(0, a).join('')}
          <span className="text-fg underline decoration-fg underline-offset-[3px]">{chars.slice(a, b).join('') || ' '}</span>
          {chars.slice(b).join('')}
          <span className="ml-2 text-fg-muted">
            {b - a > 1 ? `characters ${a + 1}–${b}` : `character ${a + 1}`}
          </span>
        </div>
      )}
      <span className="text-small text-fg-tertiary">Export is refused until the name is fixed.</span>
    </div>
  );
}

/**
 * The file name template (FR-EXP-04; v7's TemplateField, TokenList and
 * TokenCompletion): typed, its tokens inserted at the caret by a chip or
 * by the list that `{` opens (↑ ↓ choose, ↵ or Tab insert, Esc closes),
 * with the name it gives the frame on show, or what's wrong.
 */
export function TemplateField({ row, labelWidth }: { row: Extract<Row, { type: 'template' }>; labelWidth: number }) {
  const input = useRef<HTMLInputElement>(null);
  const [focused, setFocused] = useState(false);
  const edit = useApp((s) => s.templateEdit);
  const text = focused ? edit.text : row.value;
  const open = focused && !edit.closed ? completion(edit.text, edit.caret, row.tokens) : null;
  const valueOf = (token: string) => row.preview?.tokens.find((t) => t.token === token)?.value ?? '';

  // An inserted token moves the caret after it.
  useLayoutEffect(() => {
    const el = input.current;
    if (el && focused && el.selectionStart !== edit.caret) el.setSelectionRange(edit.caret, edit.caret);
  }, [focused, edit.text, edit.caret]);

  /** Typing starts from the template as set. */
  const begin = (caret = row.value.length) => app().beginTemplateEdit(row.value, caret);

  const insert = (name: string) => {
    if (!focused) begin();
    app().insertTemplateToken(name);
    input.current?.focus();
  };

  return (
    <div data-component="TemplateField" className="flex flex-none flex-col gap-1.5">
      <div className="flex flex-wrap items-center gap-x-2.5 gap-y-[5px]">
        <span className="text-small text-fg-tertiary" style={{ flex: `0 0 ${labelWidth}px` }}>
          <LabelTip tip={row.tip}>{row.label}</LabelTip>
        </span>
        <div className="relative min-w-0 flex-[1_1_200px]">
          <input
            ref={input}
            data-ctl={row.key}
            data-key-scope={open ? 'tokenList' : undefined}
            aria-label={row.label}
            spellCheck={false}
            value={text}
            onFocus={(e) => {
              begin(e.currentTarget.selectionStart ?? row.value.length);
              setFocused(true);
            }}
            onBlur={() => setFocused(false)}
            onChange={(e) => app().editTemplate(e.currentTarget.value, e.currentTarget.selectionStart ?? 0)}
            onSelect={(e) => app().moveTemplateCaret(e.currentTarget.selectionStart ?? 0)}
            className={cn(
              'h-[26px] w-full rounded-control border bg-field px-2 font-mono text-[12px] text-fg outline-none',
              row.preview?.error ? 'border-fg' : 'border-selected focus:border-accent',
            )}
          />
          {open && (
            <div
              data-component="TokenCompletion"
              role="listbox"
              className="absolute inset-x-0 top-[30px] z-10 flex flex-col rounded-control border border-line-strong bg-raised py-1 shadow-lg"
            >
              {open.matches.map((t, i) => (
                <button
                  key={t.token}
                  type="button"
                  role="option"
                  aria-selected={i === edit.hi}
                  tabIndex={-1}
                  onMouseDown={(e) => e.preventDefault()}
                  onClick={() => insert(t.name)}
                  className={cn(
                    'flex h-[26px] items-center gap-2 px-2 text-left',
                    i === edit.hi ? 'bg-selected' : 'hover:bg-hover',
                  )}
                >
                  <span className="w-2 font-mono text-[10px] text-accent">{i === edit.hi ? '▸' : ''}</span>
                  <span className="font-mono text-[12px] text-fg">{`{${t.name}}`}</span>
                  <span className="min-w-0 flex-1 truncate text-[11px] text-fg-tertiary">{TOKENS[t.token].help}</span>
                  <span className="font-mono text-[11px] text-fg-soft">{valueOf(t.token)}</span>
                </button>
              ))}
            </div>
          )}
        </div>
      </div>
      <div className="flex flex-wrap items-start gap-x-2.5 gap-y-[5px]">
        <span style={{ flex: `0 0 ${labelWidth}px` }} />
        <div className="flex min-w-0 flex-[1_1_200px] flex-col gap-1.5">
          <div data-component="TokenList" className="flex flex-wrap gap-1">
            {row.tokens.map((t) => (
              <button
                key={t.token}
                type="button"
                tabIndex={-1}
                title={TOKENS[t.token].help}
                onMouseDown={(e) => e.preventDefault()}
                onClick={() => insert(t.name)}
                className="h-5 rounded-badge border border-line-strong px-1.5 font-mono text-[11px] text-fg-soft hover:bg-hover hover:text-fg"
              >
                {`{${t.name}}`}
              </button>
            ))}
          </div>
          <span className="font-mono text-[10.5px] text-fg-muted">Click a token, or type {'{'} in the field</span>
          {row.preview?.error ? (
            <ErrorNote error={row.preview.error} text={row.value} />
          ) : (
            row.preview?.name && (
              <div className="flex flex-wrap items-baseline gap-2 font-mono">
                <span className="text-[12px] text-fg">→ {row.preview.name}</span>
                <span className="text-[10.5px] text-fg-muted">frame {valueOf('frame')}</span>
              </div>
            )
          )}
        </div>
      </div>
    </div>
  );
}
