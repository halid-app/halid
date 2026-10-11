/** [1,2,3,5,7,8] → "1–3, 5, 7–8"; empty → "—". */
export function frameRanges(ns: readonly number[]): string {
  const out: string[] = [];
  let start: number | null = null;
  let prev = 0;
  const flush = () => {
    if (start !== null) out.push(start === prev ? `${start}` : `${start}–${prev}`);
  };
  for (const n of ns) {
    if (start === null) start = prev = n;
    else if (n === prev + 1) prev = n;
    else {
      flush();
      start = prev = n;
    }
  }
  flush();
  return out.join(', ') || '—';
}
