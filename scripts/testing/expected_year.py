"""What must happen in a simulated year, computed from the list of its arrivals, the offer and the calendar alone.

This is a second implementation of the rules a shop follows: how long a cart holds a time, when nothing is free, when a loan is
due and marked as late, and what a month of use costs. It shares no code with the server and reads no answer of the shop.
"""
from collections import Counter
from datetime import datetime, timezone
from hashlib import sha256
import json

DAY = 86_400
CART_HOLDS = DAY           # a cart keeps its time for a day
MONTH_CLOSES_AFTER = DAY   # the shop bills a month one day after its end


def moment(at):
    return datetime.fromtimestamp(at, timezone.utc)


def month(at):
    return moment(at).strftime('%Y-%m')


def next_midnight(at):
    """The first midnight that is not before a moment."""
    return -(-at // DAY) * DAY


def months(first, last):
    """Every month from the one of a moment to the one of another."""
    year, number = moment(first).year, moment(first).month
    while f'{year}-{number:02}' <= month(last):
        yield f'{year}-{number:02}'
        year, number = (year + 1, 1) if number == 12 else (year, number + 1)


def busy(taken, start, end):
    """The most things that are booked at one moment between two moments."""
    points = {start} | {one['from'] for one in taken if start < one['from'] < end}
    return max(sum(one['from'] <= point < one['to'] for one in taken) for point in points)


def outcomes(arrivals, capacity):
    """Whom the shop refuses, who leaves, and who orders."""
    taken, came = [], {}
    for one in sorted(arrivals, key=lambda one: (one['at'], one['number'])):
        held = [other for other in taken if other['until'] is None or other['until'] > one['at']]
        if busy(held, one['startsAt'], one['endsAt']) >= capacity:
            came[one['number']] = 'refused'
            continue
        came[one['number']] = 'left' if one['leaves'] else 'ordered'
        taken.append({'from': one['startsAt'], 'to': one['endsAt'], 'until': one['at'] + CART_HOLDS if one['leaves'] else None})
    return came


def used(one, back):
    """The units of every month between the hand-over and the return, day by day."""
    units = Counter()
    for day in range(one['startsAt'] // DAY, back // DAY):
        units[month(day * DAY)] += one['unitsPerDay']
    return units


def bills(one, back, usage):
    """What the shop bills for use: every month from the order to the return, at its base price and the units above the included."""
    units, made = used(one, back), []
    for period in months(one['at'], back):
        count = units.get(period, 0)
        extra = max(0, count - usage['includedUnits'])
        made.append({'period': period, 'units': count, 'totalMinor': usage['baseMinor'] + extra * usage['minorPerUnit']})
    return made


def bookings(arrivals, offer):
    """Every booking as the shop has to record it, by its number."""
    capacity, came = offer['loan']['capacity'], outcomes(arrivals, offer['loan']['capacity'])
    made = {}
    for one in arrivals:
        entry = made[one['number']] = {'outcome': came[one['number']], 'arrival': one}
        if entry['outcome'] != 'ordered':
            continue
        due, back = one['endsAt'], one['endsAt'] + one['returnsAfterDays'] * DAY
        # The shop looks for what is late once a day, at midnight.
        marked = next_midnight(due)
        entry.update(paidAt=one['at'] + one['paysAfterDays'] * DAY, handedOverAt=one['startsAt'], returnedAt=back, dueAt=due,
                     overdueAt=marked if marked < back else None, totalMinor=offer['loan']['priceMinor'],
                     bills=bills(one, back, offer['usage']) if offer['usage'] else [])
    ordered = [entry for entry in made.values() if entry['outcome'] == 'ordered']
    # A thing that comes back at a moment can go out again at once; who booked first is served first.
    for entry in ordered:
        now = entry['handedOverAt']
        out = sum(1 for other in ordered if other is not entry and other['returnedAt'] > now
                  and (other['handedOverAt'], other['arrival']['number']) < (now, entry['arrival']['number']))
        entry['missing'] = out >= capacity
    return made


def peak(spans):
    """The largest sum at one moment and the first moment it was reached."""
    best = (0, None)
    for point in sorted({start for start, _, _ in spans}):
        total = sum(amount for start, end, amount in spans if start <= point < end)
        if total > best[0]:
            best = (total, point)
    return best


def figures(made, offer, calendar):
    """Every calculated figure of the report: name to value and moment."""
    entries = list(made.values())
    ordered = [entry for entry in entries if entry['outcome'] == 'ordered']
    billed = [bill for entry in ordered for bill in entry['bills']]
    end = calendar['start'] + calendar['days'] * DAY
    out = [(entry['handedOverAt'], entry['returnedAt'], 1) for entry in ordered]
    unpaid = [(entry['arrival']['at'], entry['paidAt'], entry['totalMinor']) for entry in ordered]
    inside = sum(max(0, min(back, end) - max(gone, calendar['start'])) for gone, back, _ in out)
    count = Counter(entry['outcome'] for entry in entries)
    plain = {'arrivals': len(entries), 'ordered': count['ordered'], 'refused': count['refused'], 'left': count['left'],
             'orderedMinor': sum(entry['totalMinor'] for entry in ordered), 'bills': len(billed),
             'billedMinor': sum(bill['totalMinor'] for bill in billed),
             'usedPermille': inside * 1000 // (offer['loan']['capacity'] * calendar['days'] * DAY),
             'lateReturns': sum(entry['overdueAt'] is not None for entry in ordered),
             'missing': sum(entry['missing'] for entry in ordered),
             'latePayments': sum(entry['paidAt'] > entry['arrival']['at'] for entry in ordered)}
    return {**{name: (value, None) for name, value in plain.items()}, 'mostOut': peak(out), 'mostUnpaidMinor': peak(unpaid)}


def recorded(booking):
    """The part of a recorded booking that [`bookings`] computes, in the same shape."""
    entry = {'outcome': booking['outcome'], 'arrival': booking['arrival']}
    if booking['outcome'] == 'ordered':
        late = [duty['overdueAt'] for duty in booking['obligations'] if duty['overdueAt'] is not None]
        entry.update(paidAt=booking['paidAt'], handedOverAt=booking['handedOverAt'], returnedAt=booking['returnedAt'], dueAt=booking['dueAt'],
                     overdueAt=late[0] if late else None, totalMinor=booking['order']['totalMinor'], bills=booking['bills'], missing=booking['missing'])
    return entry


def digest(report, found):
    """The digest of a result by the documented rule: SHA-256 over compact JSON with sorted keys."""
    fields = ('arrival', 'outcome', 'refusal', 'paidAt', 'handedOverAt', 'dueAt', 'missing', 'returnedAt', 'readings', 'settledAt', 'bills', 'obligations')
    happened = [{**{name: one[name] for name in fields}, 'totalMinor': one['order'] and one['order']['totalMinor']} for one in found]
    document = {'calendar': report['calendar'], 'seed': report['seed'],
                'assumptions': [[line['name'], line['value']] for line in report['assumptions']], 'bookings': happened}
    return sha256(json.dumps(document, sort_keys=True, separators=(',', ':'), ensure_ascii=False).encode()).hexdigest()
