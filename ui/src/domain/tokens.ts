// The template tokens' words (FR-EXP-04); which exist comes from the backend's registry (`halid_state::template`).
import type { Token } from '../backend/contract.gen';

export const TOKENS = {
  original: { help: 'The RAW file’s name, without its extension' },
  roll: { help: 'The roll’s name' },
  stock: { help: 'The film stock' },
  scan: { help: 'The scan’s number in its roll' },
  variant: { help: 'The variant’s name' },
  frame: { help: 'The frame’s number on the roll (edge print)' },
  n: { help: 'The frame’s place in this export, from 1' },
  shotDate: { help: 'The roll’s first shot date' },
  scanDate: { help: 'The scan date' },
} as const satisfies Record<Token, { help: string }>;
