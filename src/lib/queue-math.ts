// Pure queue/session arithmetic used by app.svelte.ts. No runes here: node:test covers it.

export const MAX_STORED_QUEUE = 4000;

export interface QueueRemoval<T> {
    changed: boolean;
    queue: T[];
    queueIndex: number | null;
    removedCurrent: boolean;
    /** Queue slot to keep playing after a current-item removal; null means stop. */
    playIndex: number | null;
}

export function removeQueueIndex<T>(
    queue: T[],
    queueIndex: number | null,
    index: number,
): QueueRemoval<T> {
    if (index < 0 || index >= queue.length) {
        return { changed: false, queue, queueIndex, removedCurrent: false, playIndex: null };
    }
    const nextQueue = queue.filter((_, i) => i !== index);
    const removedCurrent = queueIndex === index;
    let nextIndex = queueIndex;
    if (nextIndex !== null) {
        if (index < nextIndex) nextIndex -= 1;
        else if (removedCurrent) {
            nextIndex = nextQueue.length > 0 ? Math.min(nextIndex, nextQueue.length - 1) : null;
        }
    }
    const playIndex =
        removedCurrent && nextIndex !== null && index < nextQueue.length ? nextIndex : null;
    return { changed: true, queue: nextQueue, queueIndex: nextIndex, removedCurrent, playIndex };
}

export interface QueueMove<T> {
    changed: boolean;
    queue: T[];
    queueIndex: number | null;
}

export function moveQueueIndex<T>(
    queue: T[],
    queueIndex: number | null,
    fromIndex: number,
    toIndex: number,
): QueueMove<T> {
    const len = queue.length;
    if (fromIndex < 0 || fromIndex >= len || toIndex < 0 || toIndex >= len || fromIndex === toIndex) {
        return { changed: false, queue, queueIndex };
    }
    const nextQueue = [...queue];
    const [moved] = nextQueue.splice(fromIndex, 1);
    nextQueue.splice(toIndex, 0, moved);

    let nextIndex = queueIndex;
    if (nextIndex !== null) {
        if (nextIndex === fromIndex) nextIndex = toIndex;
        else if (fromIndex < nextIndex && toIndex >= nextIndex) nextIndex -= 1;
        else if (fromIndex > nextIndex && toIndex <= nextIndex) nextIndex += 1;
    }
    return { changed: true, queue: nextQueue, queueIndex: nextIndex };
}

export interface QueueWindow<T> {
    items: T[];
    index: number;
}

// Keeps the playing item inside the stored slice and points index at it.
export function queueWindow<T>(items: T[], index: number, max = MAX_STORED_QUEUE): QueueWindow<T> {
    if (items.length <= max) return { items, index };
    const current = Math.max(0, Math.min(index, items.length - 1));
    const start = Math.max(0, Math.min(current - Math.floor(max / 2), items.length - max));
    return { items: items.slice(start, start + max), index: current - start };
}

export function restoredQueueIndex(
    queueLength: number,
    matchIndex: number,
    storedIndex: number,
): number | null {
    if (queueLength <= 0) return null;
    if (matchIndex >= 0) return Math.min(matchIndex, queueLength - 1);
    return Math.max(0, Math.min(storedIndex, queueLength - 1));
}
