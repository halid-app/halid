import { commitField } from '../../commands/controls';
import type { ControlModel } from '../../controls/model';
import { controlKeys } from '../../keys/describe';
import { cn } from '../../lib/cn';
import { useApp } from '../../store/app';
import { ScopeTag } from './ScopeTag';
import { Segmented, Slider } from '../../ui';
import { LabelTip, labelTipOnFocus } from '../app/LabelTip';

/** A slider and its value field, which takes a typed value (↵ uses it, Esc reverts). */
function RangeControl({ c }: { c: ControlModel }) {
  if (c.kind.type !== 'range') return null;
  const { min, max, step, default: def } = c.kind;
  const keys = controlKeys();
  return (
    <div className="grid min-w-0 flex-[1_1_--spacing(50)] grid-cols-[minmax(0,1fr)_var(--spacing-slider-value-field)] items-center gap-2">
      <Slider
        id={c.id}
        label={c.label}
        min={min}
        max={max}
        step={step}
        value={Number(c.value)}
        defaultValue={def}
        disabled={c.disabled}
        onSet={(value, drag) => c.change({ type: 'set', value }, drag)}
        onReset={() => c.change({ type: 'reset' })}
        title={`Double-click to reset · ${keys.adjust} adjust · ${keys.reset} default`}
      />
      <input
        // A new value from the backend shows; what's typed stays until then.
        key={c.text}
        defaultValue={c.text}
        data-ctl-input={c.id}
        data-key-scope="controlField"
        aria-label={`${c.label}, typed`}
        tabIndex={-1}
        disabled={c.disabled}
        onFocus={(e) => e.currentTarget.select()}
        onBlur={(e) => commitField(e.currentTarget)}
        className={cn(
          'h-5.5 w-slider-value-field rounded-badge border border-selected bg-field px-1.5 text-right font-mono text-meta font-medium tabular-nums outline-none focus:border-accent',
          c.changed ? 'text-accent' : 'text-fg-soft',
        )}
      />
    </div>
  );
}

/** A number in pixels, typed or stepped: no slider over a range that wide. */
function NumberControl({ c }: { c: ControlModel }) {
  if (c.kind.type !== 'range') return null;
  const keys = controlKeys();
  return (
    <div
      data-component="NumberControl"
      data-ctl={c.id}
      data-key-scope="controls"
      tabIndex={c.disabled ? -1 : 0}
      role="spinbutton"
      aria-label={c.label}
      aria-valuemin={c.kind.min}
      aria-valuemax={c.kind.max}
      aria-valuenow={Number(c.value)}
      title={`${keys.adjust} adjust · ${keys.type} type a value · ${keys.reset} default`}
      className="flex-[0_1_auto] rounded-badge focus:focus-ring"
    >
      <input
        key={c.text}
        defaultValue={c.text}
        data-ctl-input={c.id}
        data-key-scope="controlField"
        aria-label={`${c.label}, typed`}
        tabIndex={-1}
        disabled={c.disabled}
        onFocus={(e) => e.currentTarget.select()}
        onBlur={(e) => commitField(e.currentTarget)}
        className={cn(
          'h-5.5 w-23 rounded-badge border border-selected bg-field px-1.5 text-right font-mono text-meta font-medium tabular-nums outline-none focus:border-accent',
          c.changed ? 'text-accent' : 'text-fg-soft',
        )}
      />
    </div>
  );
}

/** A choice or a toggle: its options side by side, the control focusable as one. */
function ChoiceControl({ c }: { c: ControlModel }) {
  const at = c.options.findIndex((o) => o.value === c.value);
  return (
    <Segmented
      control={{ id: c.id, disabled: c.disabled }}
      aria-label={c.label}
      size="sm"
      options={c.options.map((o, i) => ({ value: String(i), label: o.label, why: o.why }))}
      value={String(at)}
      onChange={(i) => {
        const o = c.options[Number(i)];
        if (o.why) useApp.getState().toast(o.why);
        else c.change({ type: 'set', value: o.value });
      }}
      accentSelected={() => c.changed}
      className="max-w-full flex-[0_1_auto] flex-wrap"
    />
  );
}

/** The label column's width, a step of the spacing scale: `basis-form-label`, `basis-36`, `basis-auto`. */
export type LabelWidth = `basis-${string}`;

export function DeckControl({ control: c, labelWidth }: { control: ControlModel; labelWidth: LabelWidth }) {
  return (
    <div
      data-component="DeckControl"
      {...labelTipOnFocus(c.tip)}
      className="flex min-h-6 flex-none flex-wrap items-center gap-x-2.5 gap-y-1.25"
      style={{ opacity: c.disabled ? 0.38 : 1 }}
    >
      <span
        className={cn(
          'flex min-w-0 shrink-0 grow-0 items-center gap-1.5 text-small',
          labelWidth,
          c.disabled ? 'text-fg-faint' : 'text-fg-tertiary',
        )}
      >
        <LabelTip tip={c.tip}>
          {c.label}
          {c.keys && <span className="ml-1.5 font-mono text-caption">{c.keys}</span>}
        </LabelTip>
        {c.all && <ScopeTag />}
      </span>
      {c.kind.type === 'range' ? (
        c.kind.unit === 'pixels' ? (
          <NumberControl c={c} />
        ) : (
          <RangeControl c={c} />
        )
      ) : (
        <ChoiceControl c={c} />
      )}
    </div>
  );
}
