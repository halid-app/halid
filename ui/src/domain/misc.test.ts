import { describe, expect, it } from 'vitest';
import { exportCount, exportSummary, frameRanges } from './exportSummary';
import { searchStocks, shortStock } from './stocks';
import { readout, readoutText, signed } from './steps';
import { seedRolls } from '../mock/seed';

describe('frameRanges', () => {
  it('collapses runs', () => {
    expect(frameRanges([1, 2, 3, 5, 7, 8])).toBe('1–3, 5, 7–8');
    expect(frameRanges([4])).toBe('4');
    expect(frameRanges([])).toBe('—');
  });
});

describe('exportSummary', () => {
  it('reports what is not accepted, and what is skipped', () => {
    const cs = seedRolls()[0].scans[0].variants[0].frames;
    const sum = exportSummary(cs);
    expect(sum).toMatchObject({
      accepted: 14,
      notAccepted: 21,
      exportable: 35,
      corrected: '16',
      auto: '17–36',
      skipped: '3',
    });
    expect(exportCount(cs, false)).toBe(14);
    expect(exportCount(cs, true)).toBe(35);
  });
});

describe('stocks', () => {
  it('matches every token against name, process and ISO', () => {
    expect(searchStocks('portra 400').map((s) => s.name)).toEqual(['Kodak Portra 400']);
    expect(searchStocks('e-6').every((s) => s.process === 'E-6')).toBe(true);
    expect(searchStocks('iso 3200').map((s) => s.name)).toEqual(['Ilford Delta 3200']);
  });
  it('drops the brand for default roll names', () => {
    expect(shortStock('Kodak Ektar 100')).toBe('Ektar 100');
    expect(shortStock('Harman Phoenix')).toBe('Harman Phoenix');
  });
});

describe('readout', () => {
  it('uses a real minus sign and greys out C/M/Y on B&W', () => {
    expect(signed(-2)).toBe('−2');
    expect(readoutText({ bw: false }, { d: 2, c: 0, m: -1, y: 0, k: 0 })).toBe('D+2 C0 M−1 Y0 K0');
    expect(readoutText({ bw: true }, { d: 2, c: 0, m: 0, y: 0, k: 0 })).toBe('D+2 K0');
    expect(
      readout({ bw: true }, { d: 0, c: 0, m: 0, y: 0, k: 0 })
        .filter((p) => p.inactive)
        .map((p) => p.label),
    ).toEqual(['C', 'M', 'Y']);
  });
});
