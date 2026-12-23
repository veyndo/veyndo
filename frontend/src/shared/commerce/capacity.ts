/** How much of a capacity pool is free: sections, calendars and time slots count it the same way. */
export type Allocation = {
  startsAt: number;
  endsAt: number;
  quantity: number;
};
export type Period = { startsAt: number; endsAt: number };

/**
 * Units that stay free through the whole period: what its busiest moment leaves, as the server counts when it books.
 * Bookings that never overlap each other do not add up.
 */
export function freeUnits(
  total: number,
  allocations: readonly Allocation[],
  period: Period,
) {
  const touching = allocations.filter(
    (a) => a.startsAt < period.endsAt && a.endsAt > period.startsAt,
  );
  // Occupancy only rises where a booking begins, so its peak is at one of these moments.
  const busiest = touching.reduce((peak, { startsAt }) => {
    const at = Math.max(startsAt, period.startsAt);
    const taken = touching
      .filter((a) => a.startsAt <= at && a.endsAt > at)
      .reduce((sum, a) => sum + a.quantity, 0);
    return Math.max(peak, taken);
  }, 0);
  return Math.max(0, total - busiest);
}

/** The next `count` calendar days from `now`, as the reader's clock shows them. */
export function nextDays(now: number, count: number): Period[] {
  const first = new Date(now * 1000);
  return Array.from({ length: count }, (_, i) => {
    const at = (day: number) =>
      new Date(
        first.getFullYear(),
        first.getMonth(),
        first.getDate() + day,
      ).getTime() / 1000;
    return { startsAt: at(i), endsAt: at(i + 1) };
  });
}
