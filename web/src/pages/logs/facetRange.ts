// The range Log Explorer counts its facets over.
import type { TimeRange } from '../../api/types';

const MINUTE = 60_000;

/**
 * While live, the range's end moves every 10 s, and the facets of a busy org take longer than that to count: keyed
 * on the live range, every request would be replaced before it answered and the panel would never show. They follow
 * it a minute at a time instead. A fixed range is counted as chosen.
 */
export function facetRange(range: TimeRange, live: boolean): TimeRange {
  if (!live) return range;
  const floor = (t: number) => Math.floor(t / MINUTE) * MINUTE;
  return { from: floor(range.from), to: floor(range.to) };
}
