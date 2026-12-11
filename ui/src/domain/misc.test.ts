import { describe, expect, it } from 'vitest';
import { useData } from '../store/data';
import { frameRanges, REVIEW_PAGES, stripInfo } from './ranges';
import { pickerStocks, searchStocks, stockText } from './stocks';
import { readout, readoutText, signed } from './steps';

describe('frameRanges', () => {
  it('collapses runs', () => {
    expect(frameRanges([1, 2, 3, 5, 7, 8])).toBe('1–3, 5, 7–8');
    expect(frameRanges([4])).toBe('4');
    expect(frameRanges([])).toBe('—');
  });

  it('names the active frame’s strip and its frames, the last strip short', () => {
    expect(stripInfo(36, 6, 14)).toBe('STRIP 3/6 · 13–18');
    expect(stripInfo(38, 6, 37)).toBe('STRIP 7/7 · 37–38');
  });

  it('names a page of Strip and Single the same way', () => {
    expect(stripInfo(36, 3, 14, 'page')).toBe('PAGE 5/12 · 13–15');
    expect(stripInfo(36, 1, 13, 'frame')).toBe('FRAME 14/36');
  });

  it('pages Strip within each strip: 35mm, half-frame, 6×4.5, 6×6 and 6×7, 6×9', () => {
    expect([6, 12, 4, 3, 2].map(REVIEW_PAGES.strip.size)).toEqual([3, 3, 2, 3, 2]);
  });
});

describe('stocks', () => {
  it('matches every token against name, process and ISO', () => {
    expect(pickerStocks('portra 400').map((s) => s.name)).toEqual(['Kodak Portra 400']);
    expect(pickerStocks('ecn-2').map((s) => s.process)).toEqual(['ecn2', 'ecn2', 'ecn2']);
    expect(pickerStocks('iso 3200').map((s) => s.name)).toEqual(['Ilford Delta 3200']);
  });

  it("lists the catalog in the backend's order, then the saved custom stocks", () => {
    expect(
      pickerStocks('')
        .slice(0, 3)
        .map((s) => s.name),
    ).toEqual(['Kodak Portra 160', 'Kodak Portra 400', 'Kodak Portra 800']);
    useData.setState({ customStocks: [{ id: 'custom-retro', name: 'Rollei Retro 80S', process: 'bw', iso: 80 }] });
    expect(pickerStocks('').at(-1)?.name).toBe('Rollei Retro 80S');
  });

  it('are written with their process and ISO', () => {
    expect(stockText({ id: 'x', name: 'Kodak Vision3 250D', process: 'ecn2', iso: 250 })).toBe(
      'Kodak Vision3 250D · ECN-2 · ISO 250',
    );
    expect(searchStocks('ecn', [{ id: 'x', name: 'Vision3', process: 'ecn2' }])).toHaveLength(1);
  });
});

describe('readout', () => {
  it('uses a real minus sign and greys out C/M/Y and S on B&W', () => {
    expect(signed(-2)).toBe('−2');
    expect(readoutText('c41', { d: 2, c: 0, m: -1, y: 0, k: 0, s: 3 })).toBe('D+2 C0 M−1 Y0 K0 S+3');
    expect(readoutText('bw', { d: 2, c: 0, m: 0, y: 0, k: 0, s: 0 })).toBe('D+2 K0');
    expect(
      readout('bw', { d: 0, c: 0, m: 0, y: 0, k: 0, s: 0 })
        .filter((p) => p.inactive)
        .map((p) => p.label),
    ).toEqual(['C', 'M', 'Y', 'S']);
  });
});
