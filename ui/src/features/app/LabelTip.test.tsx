import { act, render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { useTip } from '../../store/tip';
import { LabelTip, labelTipOnFocus } from './LabelTip';

describe('LabelTip', () => {
  it('shows while keyboard focus is on its control, as while the pointer is on the label', () => {
    render(
      <div {...labelTipOnFocus('What it does')}>
        <LabelTip tip="What it does">Label</LabelTip>
        <button type="button">Control</button>
      </div>,
    );
    act(() => screen.getByRole('button').focus());
    expect(useTip.getState().tip?.text).toBe('What it does');
    act(() => screen.getByRole('button').blur());
    expect(useTip.getState().tip).toBeNull();
  });
});
