// Pure next/prev/preload decisions for the playback queue, testable without runes or Tauri.
import type { LoopMode, SleepTimerMode } from './types';

// Same normalization the store applies to queue paths (case and separator insensitive).
const queuePathKey = (path: string) => path.replace(/\\/g, '/').toLowerCase();

export type NextPlan =
    | { kind: 'sleep-stop' }
    | { kind: 'play'; index: number }
    | { kind: 'stop' };

export function planNext(
    manual: boolean,
    sleepTimerMode: SleepTimerMode,
    trackId: number,
    queueIndex: number,
    queueLength: number,
    loopMode: LoopMode,
): NextPlan {
    // Sleep timer only stops at a natural finish of a real track, never on a manual skip.
    if (!manual && trackId > 0 && sleepTimerMode === 'track') {
        return { kind: 'sleep-stop' };
    }
    if (loopMode === 'one') return { kind: 'play', index: queueIndex };
    const nextIndex = queueIndex + 1;
    if (nextIndex < queueLength) return { kind: 'play', index: nextIndex };
    if (loopMode === 'all') return { kind: 'play', index: 0 };
    return { kind: 'stop' };
}

export type PrevPlan = { kind: 'restart' } | { kind: 'play'; index: number };

export function planPrev(
    positionMs: number,
    queueIndex: number,
    queueLength: number,
    loopMode: LoopMode,
): PrevPlan {
    if (positionMs > 3000) return { kind: 'restart' };
    const prevIndex = queueIndex - 1;
    if (prevIndex >= 0) return { kind: 'play', index: prevIndex };
    if (loopMode === 'all') return { kind: 'play', index: queueLength - 1 };
    return { kind: 'restart' };
}

/**
 * Queue index the backend advanced to: the next slot (or 0 when looping all),
 * then any slot; -1 when the incoming path is not in the queue.
 */
export function resolveQueueAdvance(
    incomingPath: string,
    queuePaths: string[],
    queueIndex: number | null,
    loopMode: LoopMode,
): number {
    const incoming = queuePathKey(incomingPath);
    if (queueIndex !== null) {
        const candidates: number[] = [];
        if (queueIndex + 1 < queuePaths.length) candidates.push(queueIndex + 1);
        if (loopMode === 'all' && queuePaths.length > 0) candidates.push(0);
        for (const idx of candidates) {
            if (queuePathKey(queuePaths[idx]) === incoming) return idx;
        }
    }
    return queuePaths.findIndex((p) => queuePathKey(p) === incoming);
}

export function preloadIndex(
    queueIndex: number | null,
    queueLength: number,
    loopMode: LoopMode,
    gaplessPlayback: boolean,
    crossfadeSeconds: number,
    sleepTimerMode: SleepTimerMode,
): number | null {
    // Crossfade also needs the next track preloaded even with gapless off.
    if (!gaplessPlayback && crossfadeSeconds <= 0) return null;
    if (sleepTimerMode === 'track') return null;
    if (queueLength === 0 || queueIndex === null) return null;
    if (loopMode === 'one') return queueIndex;
    if (queueIndex + 1 < queueLength) return queueIndex + 1;
    if (loopMode === 'all') return 0;
    return null;
}

/**
 * Determines whether Android's MediaEvent::Next already promoted a preloaded track
 * in the native engine (including same-path repeat-one preloads).
 */
export function didNativeNextAdvance(params: {
    beforePath: string | null;
    afterPath: string | null;
    beforePosMs: number;
    afterPosMs: number;
    afterIsPlaying: boolean;
    afterIsPaused: boolean;
    preloadedIndex: number | null;
    queueIndex: number | null;
}): boolean {
    if (!params.afterPath) return false;
    if (!params.beforePath) return true;
    if (queuePathKey(params.afterPath) !== queuePathKey(params.beforePath)) return true;
    return (
        params.preloadedIndex !== null &&
        params.preloadedIndex === params.queueIndex &&
        params.afterIsPlaying &&
        !params.afterIsPaused &&
        params.afterPosMs <= params.beforePosMs &&
        params.afterPosMs < 2000
    );
}
