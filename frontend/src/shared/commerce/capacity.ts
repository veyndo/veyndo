/** How much of a capacity pool is free: sections, calendars and time slots count it the same way. */
export type Allocation = {
  startsAt: number;
  endsAt: number;
  quantity: number;
};
export type Period = { startsAt: number; endsAt: number };

/** Units nobody holds in the whole period; every booking that touches it counts, as the server counts it. */
export const freeUnits = (
  total: number,
  allocations: readonly Allocation[],
  period: Period,
) =>
  Math.max(
    0,
    total -
      allocations
        .filter((a) => a.startsAt < period.endsAt && a.endsAt > period.startsAt)
        .reduce((sum, a) => sum + a.quantity, 0),
  );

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
