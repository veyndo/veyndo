/** The one count of free places: a window has as many as its busiest moment leaves, by the rule the server books with. */
import { describe, expect, it } from "vitest";
import { freeUnits } from "../../src/shared/commerce/capacity";

const booked = (startsAt: number, endsAt: number, quantity = 1) => ({
  startsAt,
  endsAt,
  quantity,
});
const day = { startsAt: 0, endsAt: 24 };

describe("free places of a window", () => {
  it.each([
    ["nothing is booked", [], 2],
    ["one booking touches the window", [booked(8, 10)], 1],
    ["two bookings follow each other", [booked(8, 10), booked(14, 16)], 1],
    ["one ends when the next begins", [booked(8, 10), booked(10, 12)], 1],
    ["two bookings overlap", [booked(8, 12), booked(11, 16)], 0],
    [
      "a long booking meets two short ones",
      [booked(0, 24), booked(8, 10), booked(14, 16)],
      0,
    ],
    ["bookings began before the window", [booked(-5, 3), booked(-2, 1)], 0],
    ["a booking ends when the window begins", [booked(-5, 0)], 2],
    ["a booking begins when the window ends", [booked(24, 30)], 2],
    ["more is booked than the pool holds now", [booked(1, 2, 5)], 0],
  ])("when %s", (_, allocations, free) => {
    expect(freeUnits(2, allocations, day)).toBe(free);
    expect(freeUnits(2, [...allocations].reverse(), day)).toBe(free);
  });
});
