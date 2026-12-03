import { act, render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { useTip } from '../../store/tip';
import { LabelTip, labelTipOnFocus } from './LabelTip';

describe('LabelTip', () => {
  it('says its tip in the status line while keyboard focus is on its control, not over the next control', () => {
    render(
      <div {...labelTipOnFocus('What it does')}>
        <LabelTip tip="What it does">Label</LabelTip>
        <button type="button">Control</button>
      </div>,
    );
    act(() => screen.getByRole('button').focus());
    expect(useTip.getState().focusTip?.text).toBe('What it does');
    expect(useTip.getState().tip).toBeNull();
    act(() => screen.getByRole('button').blur());
    expect(useTip.getState().focusTip).toBeNull();
  });
});
