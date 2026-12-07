import assert from 'node:assert/strict';
import { test } from 'node:test';
import { sleepTimerRemainingSec } from './sleep-timer.ts';

test('full duration at the start', () => {
    assert.equal(sleepTimerRemainingSec(1_000_000 + 900_000, 1_000_000), 900);
});

test('rounds up while any part of a second remains', () => {
    assert.equal(sleepTimerRemainingSec(1_000_000 + 900_000, 1_001_000), 899);
});

test('zero exactly at the deadline and past it', () => {
    assert.equal(sleepTimerRemainingSec(1_000_000, 1_000_000), 0);
    assert.equal(sleepTimerRemainingSec(1_000_000, 1_061_000), 0);
});
