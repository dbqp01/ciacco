import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
    MAX_STORED_QUEUE,
    moveQueueIndex,
    queueWindow,
    removeQueueIndex,
    restoredQueueIndex,
} from './queue-math.ts';

const queue = ['A', 'B', 'C'];

test('remove before current shifts the index down', () => {
    const result = removeQueueIndex(queue, 1, 0);
    assert.deepEqual(result.queue, ['B', 'C']);
    assert.equal(result.queueIndex, 0);
    assert.equal(result.removedCurrent, false);
    assert.equal(result.playIndex, null);
});

test('remove current middle continues at the item that took its slot', () => {
    const result = removeQueueIndex(queue, 1, 1);
    assert.deepEqual(result.queue, ['A', 'C']);
    assert.equal(result.queueIndex, 1);
    assert.equal(result.removedCurrent, true);
    assert.equal(result.playIndex, 1);
});

test('remove current last stops instead of jumping back', () => {
    const result = removeQueueIndex(queue, 2, 2);
    assert.deepEqual(result.queue, ['A', 'B']);
    assert.equal(result.queueIndex, 1);
    assert.equal(result.removedCurrent, true);
    assert.equal(result.playIndex, null);
});

test('remove after current leaves the index untouched', () => {
    const result = removeQueueIndex(queue, 1, 2);
    assert.deepEqual(result.queue, ['A', 'B']);
    assert.equal(result.queueIndex, 1);
    assert.equal(result.playIndex, null);
});

test('remove with an out-of-range index is a no-op', () => {
    assert.equal(removeQueueIndex(queue, 1, 5).changed, false);
    assert.equal(removeQueueIndex(queue, 1, -1).changed, false);
});

test('move down across the current index keeps the current track playing', () => {
    const result = moveQueueIndex(queue, 1, 0, 1);
    assert.deepEqual(result.queue, ['B', 'A', 'C']);
    assert.equal(result.queueIndex, 0);
});

test('move up across the current index keeps the current track playing', () => {
    const result = moveQueueIndex(queue, 1, 2, 0);
    assert.deepEqual(result.queue, ['C', 'A', 'B']);
    assert.equal(result.queueIndex, 2);
});

test('moving the current item onto another slot follows it', () => {
    assert.equal(moveQueueIndex(queue, 1, 1, 2).queueIndex, 2);
    assert.equal(moveQueueIndex(queue, 1, 1, 0).queueIndex, 0);
});

test('move with equal or out-of-range indices is a no-op', () => {
    assert.equal(moveQueueIndex(queue, 1, 1, 1).changed, false);
    assert.equal(moveQueueIndex(queue, 1, 0, 3).changed, false);
    assert.equal(moveQueueIndex(queue, 1, -1, 0).changed, false);
});

test('queue window keeps the current track and adjusts its index', () => {
    const items = Array.from({ length: 100 }, (_, i) => i);
    const windowed = queueWindow(items, 50, 10);
    assert.deepEqual(windowed.items, [45, 46, 47, 48, 49, 50, 51, 52, 53, 54]);
    assert.equal(windowed.items[windowed.index], 50);
});

test('queue window clamps at both ends', () => {
    const items = Array.from({ length: 100 }, (_, i) => i);
    assert.deepEqual(queueWindow(items, 0, 10), { items: items.slice(0, 10), index: 0 });
    const tail = queueWindow(items, 99, 10);
    assert.deepEqual(tail.items, items.slice(90));
    assert.equal(tail.items[tail.index], 99);
});

test('queue window leaves small queues untouched', () => {
    assert.deepEqual(queueWindow(['A', 'B'], 1), { items: ['A', 'B'], index: 1 });
    assert.equal(MAX_STORED_QUEUE, 4000);
});

test('restore resolves the current path first and clamps the fallback', () => {
    assert.equal(restoredQueueIndex(5, 3, 0), 3);
    assert.equal(restoredQueueIndex(5, -1, 4), 4);
    assert.equal(restoredQueueIndex(5, -1, 99), 4);
    assert.equal(restoredQueueIndex(5, -1, -2), 0);
    assert.equal(restoredQueueIndex(0, -1, 0), null);
});
