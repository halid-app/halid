// How much slower than a developer's machine the runner may be: CI's are,
// and their WebKitGTK draws in software (llvmpipe). One factor for every
// wait the real-app specs set (#164). The latency checks keep their own
// thresholds: this only gives slow work longer to finish.

export const SLOW = Number(process.env.FC_E2E_SLOW ?? (process.env.CI ? 3 : 1));

/** `ms`, on this runner. */
export const slow = (ms: number) => Math.round(ms * SLOW);
