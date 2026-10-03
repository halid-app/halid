import { describe, expect, it } from 'vitest';
import { useData } from '../store/data';
import { exportCount, exportSummary, frameRanges } from './exportSummary';
import { pickerStocks, searchStocks, stockText } from './stocks';
import { readout, readoutText, signed } from './steps';
import { scansOf, summaryFrames, variantOf } from './rolls';

describe('frameRanges', () => {
  it('collapses runs', () => {
    expect(frameRanges([1, 2, 3, 5, 7, 8])).toBe('1–3, 5, 7–8');
    expect(frameRanges([4])).toBe('4');
    expect(frameRanges([])).toBe('—');
  });
});

describe('exportSummary', () => {
  it('reports what is not accepted, and what is skipped', () => {
    const d = useData.getState();
    const { scan, variant } = variantOf(scansOf(d.rolls.cs, d.setups, d.flats), d.rolls.cs.pick);
    const states = summaryFrames(scan, variant).map((f) => f.state);
    expect(exportSummary(states)).toMatchObject({
      accepted: 14,
      notAccepted: 21,
      exportable: 35,
      corrected: '16',
      auto: '17–36',
      skipped: '3',
    });
    expect(exportCount(states, false)).toBe(14);
    expect(exportCount(states, true)).toBe(35);
  });
});

describe('stocks', () => {
  it('matches every token against name, process and ISO', () => {
    expect(pickerStocks('portra 400').map((s) => s.name)).toEqual(['Kodak Portra 400']);
    expect(pickerStocks('e-6').every((s) => s.process === 'e6')).toBe(true);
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
