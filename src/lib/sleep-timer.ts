/** Wall-clock sleep-timer math. Kept free of runes so node:test can import it. */
export function sleepTimerRemainingSec(endsAtMs: number, nowMs: number): number {
    return Math.max(0, Math.ceil((endsAtMs - nowMs) / 1000));
}
