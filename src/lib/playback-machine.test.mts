import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
    didNativeNextAdvance,
    planNext,
    planPrev,
    preloadIndex,
    resolveQueueAdvance,
} from './playback-machine.ts';

test('planNext advances to the next index', () => {
    assert.deepEqual(planNext(false, 'off', 7, 0, 3, 'none'), { kind: 'play', index: 1 });
});

test('planNext stops at the end of the queue with loop none', () => {
    assert.deepEqual(planNext(false, 'off', 7, 2, 3, 'none'), { kind: 'stop' });
});

test('planNext wraps to the first index with loop all', () => {
    assert.deepEqual(planNext(false, 'off', 7, 2, 3, 'all'), { kind: 'play', index: 0 });
});

test('planNext repeats the current index with loop one, even at the last', () => {
    assert.deepEqual(planNext(false, 'off', 7, 2, 3, 'one'), { kind: 'play', index: 2 });
});

test('planNext stops the sleep timer at a natural finish with sleep track', () => {
    assert.deepEqual(planNext(false, 'track', 7, 0, 3, 'none'), { kind: 'sleep-stop' });
});

test('planNext never sleep-stops a manual skip', () => {
    assert.deepEqual(planNext(true, 'track', 7, 0, 3, 'none'), { kind: 'play', index: 1 });
});

test('planNext never sleep-stops a track with id 0', () => {
    assert.deepEqual(planNext(false, 'track', 0, 0, 3, 'none'), { kind: 'play', index: 1 });
});

test('planNext stops a single-element queue with loop none', () => {
    assert.deepEqual(planNext(false, 'off', 7, 0, 1, 'none'), { kind: 'stop' });
});

test('planNext repeats a single-element queue with loop one', () => {
    assert.deepEqual(planNext(false, 'off', 7, 0, 1, 'one'), { kind: 'play', index: 0 });
});

test('planPrev goes to the previous index', () => {
    assert.deepEqual(planPrev(0, 2, 3, 'none'), { kind: 'play', index: 1 });
});

test('planPrev restarts the current track past 3000 ms', () => {
    assert.deepEqual(planPrev(3001, 2, 3, 'none'), { kind: 'restart' });
});

test('planPrev goes to the previous track at exactly 3000 ms', () => {
    assert.deepEqual(planPrev(3000, 2, 3, 'none'), { kind: 'play', index: 1 });
});

test('planPrev wraps to the last index with loop all at the start', () => {
    assert.deepEqual(planPrev(0, 0, 3, 'all'), { kind: 'play', index: 2 });
});

test('planPrev restarts at the start with loop none', () => {
    assert.deepEqual(planPrev(0, 0, 3, 'none'), { kind: 'restart' });
});

test('planPrev wraps a single-element queue to itself with loop all', () => {
    assert.deepEqual(planPrev(0, 0, 1, 'all'), { kind: 'play', index: 0 });
});

test('preloadIndex points at the next index', () => {
    assert.equal(preloadIndex(0, 3, 'none', true, 0, 'off'), 1);
});

test('preloadIndex points at the current index with loop one', () => {
    assert.equal(preloadIndex(1, 3, 'one', true, 0, 'off'), 1);
});

test('preloadIndex wraps to 0 at the end with loop all', () => {
    assert.equal(preloadIndex(2, 3, 'all', true, 0, 'off'), 0);
});

test('preloadIndex returns null at the end with loop none', () => {
    assert.equal(preloadIndex(2, 3, 'none', true, 0, 'off'), null);
});

test('preloadIndex returns null with gapless off and no crossfade', () => {
    assert.equal(preloadIndex(0, 3, 'none', false, 0, 'off'), null);
});

test('preloadIndex keeps the next with crossfade on and gapless off', () => {
    assert.equal(preloadIndex(0, 3, 'none', false, 4, 'off'), 1);
});

test('preloadIndex returns null with sleep track armed', () => {
    assert.equal(preloadIndex(0, 3, 'none', true, 0, 'track'), null);
});

test('preloadIndex returns null with an empty queue or null index', () => {
    assert.equal(preloadIndex(0, 0, 'none', true, 0, 'off'), null);
    assert.equal(preloadIndex(null, 3, 'none', true, 0, 'off'), null);
});

test('preloadIndex returns null for a single-element queue with loop none', () => {
    assert.equal(preloadIndex(0, 1, 'none', true, 0, 'off'), null);
});

test('preloadIndex repeats a single-element queue with loop one', () => {
    assert.equal(preloadIndex(0, 1, 'one', true, 0, 'off'), 0);
});

test('resolveQueueAdvance picks the next queue slot', () => {
    const queue = ['a/1.flac', 'a/2.flac', 'a/3.flac'];
    assert.equal(resolveQueueAdvance('a/2.flac', queue, 0, 'none'), 1);
});

test('resolveQueueAdvance wraps to the first slot with loop all', () => {
    const queue = ['a/1.flac', 'a/2.flac', 'a/3.flac'];
    assert.equal(resolveQueueAdvance('a/1.flac', queue, 2, 'all'), 0);
});

test('resolveQueueAdvance finds an arbitrary slot, not just the next one', () => {
    const queue = ['a/1.flac', 'a/2.flac', 'a/3.flac'];
    assert.equal(resolveQueueAdvance('a/3.flac', queue, 0, 'none'), 2);
});

test('resolveQueueAdvance matches by normalized path', () => {
    const queue = ['C:\\Music\\One.flac', 'c:/music/two.flac'];
    assert.equal(resolveQueueAdvance('c:\\MUSIC\\TWO.flac', queue, 0, 'none'), 1);
});

test('resolveQueueAdvance returns -1 when the path is not queued', () => {
    assert.equal(resolveQueueAdvance('x.flac', ['a.flac'], 0, 'all'), -1);
    assert.equal(resolveQueueAdvance('x.flac', [], null, 'none'), -1);
});

test('didNativeNextAdvance detects path change across separators and case', () => {
    assert.equal(
        didNativeNextAdvance({
            beforePath: 'C:\\Music\\One.flac',
            afterPath: 'c:/music/one.flac',
            beforePosMs: 12000,
            afterPosMs: 12200,
            afterIsPlaying: true,
            afterIsPaused: false,
            preloadedIndex: 1,
            queueIndex: 0,
        }),
        false,
    );
    assert.equal(
        didNativeNextAdvance({
            beforePath: 'C:\\Music\\One.flac',
            afterPath: 'c:/music/two.flac',
            beforePosMs: 12000,
            afterPosMs: 0,
            afterIsPlaying: true,
            afterIsPaused: false,
            preloadedIndex: 1,
            queueIndex: 0,
        }),
        true,
    );
});

test('didNativeNextAdvance detects same-path loop-one preload restart without double advance', () => {
    assert.equal(
        didNativeNextAdvance({
            beforePath: '/music/song.flac',
            afterPath: '/music/song.flac',
            beforePosMs: 45000,
            afterPosMs: 120,
            afterIsPlaying: true,
            afterIsPaused: false,
            preloadedIndex: 0,
            queueIndex: 0,
        }),
        true,
    );
    assert.equal(
        didNativeNextAdvance({
            beforePath: '/music/song.flac',
            afterPath: '/music/song.flac',
            beforePosMs: 45000,
            afterPosMs: 45100,
            afterIsPlaying: true,
            afterIsPaused: false,
            preloadedIndex: 0,
            queueIndex: 0,
        }),
        false,
    );
});
