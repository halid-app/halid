// The camera and lens suggestions (FR-LIB-06): from earlier rolls, most
// recent first, each once; a lens used with the camera typed first.
import { describe, expect, it } from 'vitest';
import type { RollEntry } from '../backend/contract.gen';
import { cameras, lenses, offered } from './suggest';

const roll = (camera: string, lens: string, start?: string) => ({ camera, lens, shot: { start } }) as RollEntry;

const ROLLS = [
  roll('Nikon FM2', 'Nikkor 50mm f/1.8', '2026-08-12'),
  roll('Leica M6', 'Summicron 35mm', '2026-09-05'),
  roll('nikon fm2', 'Nikkor 28mm f/2.8', '2026-07-01'),
  roll('', '', '2026-09-30'),
  roll('Hasselblad 500C/M', 'Planar 80mm'),
];

describe('camera and lens suggestions', () => {
  it('offers the cameras on earlier rolls, most recent first, each once, none made up', () => {
    expect(cameras(ROLLS)).toEqual(['Leica M6', 'Nikon FM2', 'Hasselblad 500C/M']);
    expect(cameras([])).toEqual([]);
  });

  it('offers the lenses used with the camera typed first', () => {
    expect(lenses(ROLLS, 'Nikon FM2')).toEqual([
      'Nikkor 50mm f/1.8',
      'Nikkor 28mm f/2.8',
      'Summicron 35mm',
      'Planar 80mm',
    ]);
    expect(lenses(ROLLS, '')).toEqual(['Summicron 35mm', 'Nikkor 50mm f/1.8', 'Nikkor 28mm f/2.8', 'Planar 80mm']);
  });

  it('narrows to what’s typed, anywhere in the name, but never offers what’s already there', () => {
    expect(offered(cameras(ROLLS), 'ni')).toEqual(['Nikon FM2']);
    expect(offered(cameras(ROLLS), 'm')).toEqual(['Leica M6', 'Nikon FM2', 'Hasselblad 500C/M']);
    expect(offered(cameras(ROLLS), 'Leica M6')).toEqual([]);
    expect(offered(cameras(ROLLS), '')).toHaveLength(3);
  });
});
