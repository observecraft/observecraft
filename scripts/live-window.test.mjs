import assert from 'node:assert/strict';
import test from 'node:test';

const { liveTickMs, slidesNow } = await import('../web/src/components/shell/liveWindow.ts');

const HOUR = 3600e3;

test('a live window slides every ten seconds, a long one more slowly', () => {
  assert.equal(liveTickMs(15 * 60e3), 10_000);
  assert.equal(liveTickMs(HOUR), 10_000);
  assert.equal(liveTickMs(24 * HOUR), 240_000);
  assert.equal(liveTickMs(30 * 24 * HOUR), 300_000);
});

test('it waits for requests still loading, up to a minute', () => {
  assert.equal(slidesNow(10_000, HOUR, false), true);
  assert.equal(slidesNow(10_000, HOUR, true), false);
  assert.equal(slidesNow(60_000, HOUR, true), true);
  assert.equal(slidesNow(60_000, 24 * HOUR, false), false);
});
