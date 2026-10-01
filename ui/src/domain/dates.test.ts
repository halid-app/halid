import { describe, expect, it } from 'vitest';
import { calendarGrid, formatDay, parseDay, shotText, showDay, toIso } from './dates';

describe('parseDay / formatDay', () => {
  it('round-trips "12 Aug 2026" and accepts long month names', () => {
    const d = parseDay('12 Aug 2026');
    expect(d && formatDay(d)).toBe('12 Aug 2026');
    expect(parseDay(' 3 July 2026 ')?.getMonth()).toBe(6);
  });

  it('rejects text and impossible days', () => {
    expect(parseDay('')).toBeNull();
    expect(parseDay('tomorrow')).toBeNull();
    expect(parseDay('31 Feb 2026')).toBeNull();
    expect(parseDay('12 Foo 2026')).toBeNull();
  });
});

describe('ISO dates', () => {
  it('are shown and typed as "12 Aug 2026"', () => {
    expect(showDay('2026-08-12')).toBe('12 Aug 2026');
    expect(showDay(undefined)).toBe('');
    expect(toIso('3 July 2026')).toBe('2026-07-03');
    expect(toIso('3 Jul')).toBeNull();
  });
});

describe('shotText', () => {
  it('shortens a range within one month', () => {
    expect(shotText({ start: '2026-08-12', end: '2026-08-19' })).toBe('12–19 Aug 2026');
  });
  it('spells out a range across months', () => {
    expect(shotText({ start: '2026-08-28', end: '2026-09-02' })).toBe('28 Aug 2026 – 2 Sep 2026');
  });
  it('handles single days and missing dates', () => {
    expect(shotText({ start: '2026-07-03' })).toBe('3 Jul 2026');
    expect(shotText({ start: '2026-07-03', end: '2026-07-03' })).toBe('3 Jul 2026');
    expect(shotText({})).toBe('no shot date');
  });
});

describe('calendarGrid', () => {
  it('is a Monday-first 7×6 grid', () => {
    const grid = calendarGrid(new Date(2026, 8, 15)); // September 2026 starts on a Tuesday
    expect(grid).toHaveLength(42);
    expect(grid[0].date.getDay()).toBe(1);
    expect(formatDay(grid[0].date)).toBe('31 Aug 2026');
    expect(grid[0].inMonth).toBe(false);
    expect(grid[1]).toMatchObject({ inMonth: true });
    expect(grid[1].date.getDate()).toBe(1);
  });
});
