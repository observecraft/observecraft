import assert from 'node:assert/strict';
import test from 'node:test';

const { facetRange } = await import('../web/src/pages/logs/facetRange.ts');

const MIN = 60_000;
const T = Date.UTC(2026, 11, 9, 16, 42, 0);

test('live: the facets follow the range a minute at a time, so a slow count is never replaced before it answers', () => {
  // The live range moves every 10 s; facets of a busy org take longer.
  const at = (s) => facetRange({ from: T + s * 1000 - 60 * MIN, to: T + s * 1000 }, true);
  assert.deepEqual(at(10), at(50));
  assert.deepEqual(at(10), { from: T - 60 * MIN, to: T });
  assert.notDeepEqual(at(50), at(70));
});

test('a fixed range is counted as chosen', () => {
  const range = { from: T - 15 * MIN + 1234, to: T + 5678 };
  assert.deepEqual(facetRange(range, false), range);
});
