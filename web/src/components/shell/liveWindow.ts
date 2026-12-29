/** The longest live mode waits for requests that are still loading. */
const LONGEST_WAIT_MS = 60_000;

/** How often live mode slides a window forward: a long one hardly changes in ten seconds, and each slide reads it whole. */
export const liveTickMs = (windowMs: number): number => Math.min(300_000, Math.max(10_000, windowMs / 360));

/**
 * Whether live mode slides now, `sinceMs` after it last did. Not over requests still loading: a slide asks for a new
 * window, so a page slower than the tick would never finish one.
 */
export const slidesNow = (sinceMs: number, windowMs: number, loading: boolean): boolean => {
  const tick = liveTickMs(windowMs);
  return sinceMs >= (loading ? Math.max(tick, LONGEST_WAIT_MS) : tick);
};
