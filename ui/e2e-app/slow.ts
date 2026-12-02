// How much slower the runner may be (CI's draw in software); latency checks keep their thresholds.

const SLOW = Number(process.env.FC_E2E_SLOW ?? (process.env.CI ? 3 : 1));

/** `ms`, on this runner. */
export const slow = (ms: number) => Math.round(ms * SLOW);
