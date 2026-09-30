import type { Process } from './types';

export interface Stock {
  name: string;
  process: Process;
  iso: number;
}

// The built-in catalog (FR-LIB-03). It ships as data with the app.
export const STOCKS: Stock[] = (
  [
    ['Kodak Portra 160', 'C-41', 160],
    ['Kodak Portra 400', 'C-41', 400],
    ['Kodak Portra 800', 'C-41', 800],
    ['Kodak Ektar 100', 'C-41', 100],
    ['Kodak Gold 200', 'C-41', 200],
    ['Kodak UltraMax 400', 'C-41', 400],
    ['Kodak Tri-X 400', 'B&W', 400],
    ['Kodak T-Max 100', 'B&W', 100],
    ['Ilford HP5 Plus', 'B&W', 400],
    ['Ilford FP4 Plus', 'B&W', 125],
    ['Ilford Delta 3200', 'B&W', 3200],
    ['Fujifilm Superia X-TRA 400', 'C-41', 400],
    ['Fujifilm Velvia 50', 'E-6', 50],
    ['Fujifilm Provia 100F', 'E-6', 100],
    ['Kodak Ektachrome E100', 'E-6', 100],
    ['CineStill 400D', 'C-41', 400],
    ['CineStill 800T', 'C-41', 800],
    ['Lomography Color Negative 800', 'C-41', 800],
  ] as const
).map(([name, process, iso]) => ({ name, process, iso }));

/** Every whitespace-separated token must appear in "name process iso N". */
export function searchStocks(query: string, stocks: Stock[] = STOCKS): Stock[] {
  const toks = query.trim().toLowerCase().split(/\s+/).filter(Boolean);
  return stocks.filter((st) => {
    const hay = `${st.name} ${st.process} iso ${st.iso}`.toLowerCase();
    return toks.every((t) => hay.includes(t));
  });
}

const BRANDS = /^(Kodak|Ilford|Fujifilm|CineStill|Lomography) /;

/** "Kodak Ektar 100" → "Ektar 100", for default roll names. */
export const shortStock = (name: string) => name.replace(BRANDS, '');
