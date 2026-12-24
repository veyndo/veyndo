"""What must happen in a simulated year, computed from the list of its arrivals, the offer, its stock and the calendar alone.

This is a second implementation of the rules a shop follows: how long a cart holds a time, when nothing is free, when a loan is
due and marked as late, what a month of use costs, what a buyer pays for the parts they chose and when a later part comes. It shares no code with the server and reads no answer of the shop.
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


def branches(offer, one):
    """What the customer of an arrival buys: the lines everybody gets and those of the parts they took."""
    chosen = [branch for group in offer.get('choices', []) for branch in group if branch['part'] in one.get('taken', [])]
    assert len(chosen) == len(offer.get('choices', [])), ('One part of every choice', one)
    return [offer, *chosen]


def loan_of(offer, one):
    [loan] = [lines['loan'] for lines in branches(offer, one) if lines.get('loan')]
    return loan


def usage_of(offer, one):
    metered = [lines['usage'] for lines in branches(offer, one) if lines.get('usage')]
    return metered[0] if metered else None


def extras_of(offer, one):
    return [extra for lines in branches(offer, one) for extra in lines.get('extras', [])]


def pools(offer):
    """The number of things in every pool the offer lends from."""
    every = [offer, *(branch for group in offer.get('choices', []) for branch in group)]
    return {lines['loan']['resource']: lines['loan']['capacity'] for lines in every if lines.get('loan')}


def outcomes(arrivals, offer, stock):
    """Whom the shop refuses, who leaves, and who orders. The time has to be free when it is reserved and the goods have to be there
    when they are ordered; whoever gets no goods gives the time back at once."""
    taken, came, left = {pool: [] for pool in pools(offer)}, {}, dict(stock)
    for one in sorted(arrivals, key=lambda one: (one['at'], one['number'])):
        loan = loan_of(offer, one)
        held = [other for other in taken[loan['resource']] if other['until'] is None or other['until'] > one['at']]
        goods = [extra['product'] for extra in extras_of(offer, one) if extra['promise'] == 'deliver']
        full = busy(held, one['startsAt'], one['endsAt']) >= loan['capacity']
        if full or not one['leaves'] and any(left[product] < 1 for product in goods):
            came[one['number']] = 'refused'
            continue
        came[one['number']] = 'left' if one['leaves'] else 'ordered'
        taken[loan['resource']].append({'from': one['startsAt'], 'to': one['endsAt'], 'until': one['at'] + CART_HOLDS if one['leaves'] else None})
        if not one['leaves']:
            left.update((product, left[product] - 1) for product in goods)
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


def arrives_later(entry, offer):
    """When each later part comes: at the last of the facts it waits for, and never without one of them. Goods are delivered with the
    order and services done with the hand-over; the shop opens access with the payment and with the part it comes in."""
    one, came = entry['arrival'], {}
    kinds = {}
    for branch in branches(offer, one):
        lines = [branch['loan']] if branch.get('loan') else []
        for line in [*lines, *branch.get('extras', [])]:
            kinds.setdefault(line['id'].split(':')[0], []).append(line.get('promise', 'loan'))
    moments = {'loan': {'started': entry['handedOverAt'], 'returned': entry['returnedAt'], 'fulfilled': entry['returnedAt'],
                        **({'damaged': entry['returnedAt']} if one.get('damaged') else {})},
               'deliver': {'fulfilled': one['at']}, 'provide_service': {'fulfilled': entry['handedOverAt']},
               'grant_access': {'started': entry['paidAt'], 'fulfilled': entry['paidAt']}}
    for part in offer.get('later', []):
        facts = [moments[kind].get(fact['condition']) for fact in part['when'] for kind in kinds.get(fact['from'], ['nothing']) if kind in moments]
        if len(facts) == len(part['when']) and None not in facts:
            came[part['part']] = max(facts)
    return came


def bookings(arrivals, offer, stock=()):
    """Every booking as the shop has to record it, by its number."""
    came = outcomes(arrivals, offer, dict(stock))
    made = {}
    for one in arrivals:
        entry = made[one['number']] = {'outcome': came[one['number']], 'arrival': one}
        if entry['outcome'] != 'ordered':
            continue
        due, back = one['endsAt'], one['endsAt'] + one['returnsAfterDays'] * DAY
        # The shop looks for what is late once a day, at midnight.
        marked = next_midnight(due)
        loan, usage = loan_of(offer, one), usage_of(offer, one)
        entry.update(paidAt=one['at'] + one['paysAfterDays'] * DAY, handedOverAt=one['startsAt'], returnedAt=back, dueAt=due,
                     overdueAt=marked if marked < back else None,
                     totalMinor=loan['priceMinor'] + sum(extra['priceMinor'] for extra in extras_of(offer, one)),
                     bills=bills(one, back, usage) if usage else [])
        entry['came'] = arrives_later(entry, offer)
    ordered = [entry for entry in made.values() if entry['outcome'] == 'ordered']
    # A thing that comes back at a moment can go out again at once; who booked first is served first.
    for entry in ordered:
        now, loan = entry['handedOverAt'], loan_of(offer, entry['arrival'])
        out = sum(1 for other in ordered if other is not entry and other['returnedAt'] > now
                  and loan_of(offer, other['arrival'])['resource'] == loan['resource']
                  and (other['handedOverAt'], other['arrival']['number']) < (now, entry['arrival']['number']))
        entry['missing'] = out >= loan['capacity']
    return made


def peak(spans):
    """The largest sum at one moment and the first moment it was reached."""
    best = (0, None)
    for point in sorted({start for start, _, _ in spans}):
        total = sum(amount for start, end, amount in spans if start <= point < end)
        if total > best[0]:
            best = (total, point)
    return best


def by_part(made, offer, calendar):
    """The figures of every part of the offer: of the customers who wanted it, or of the orders it came to."""
    found = {}
    for branch in (branch for group in offer.get('choices', []) for branch in group):
        wanted = {number: entry for number, entry in made.items() if branch['part'] in entry['arrival']['taken']}
        capacity = branch['loan']['capacity'] if branch.get('loan') else None
        found[branch['part'], 'chosen'] = figures(wanted, offer, calendar, capacity)
    for later in offer.get('later', []):
        ordered = [entry for entry in made.values() if entry['outcome'] == 'ordered']
        came = [entry for entry in ordered if later['part'] in entry['came']]
        plain = {'came': len(came), 'stayedAway': len(ordered) - len(came), 'orderedMinor': sum(entry['totalMinor'] for entry in came)}
        found[later['part'], 'later'] = {name: (value, None) for name, value in plain.items()}
    return found


def figures(made, offer, calendar, capacity=None):
    """Every calculated figure of the report: name to value and moment."""
    entries = list(made.values())
    capacity = capacity or sum(pools(offer).values())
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
             'usedPermille': inside * 1000 // (capacity * calendar['days'] * DAY),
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
                     overdueAt=late[0] if late else None, totalMinor=booking['order']['totalMinor'], bills=booking['bills'], missing=booking['missing'],
                     came={came['part']: came['at'] for came in booking.get('came', [])})
    return entry


def digest(report, found):
    """The digest of a result by the documented rule: SHA-256 over compact JSON with sorted keys."""
    fields = ('arrival', 'outcome', 'refusal', 'paidAt', 'handedOverAt', 'dueAt', 'missing', 'returnedAt', 'readings', 'settledAt', 'bills', 'obligations')
    happened = [{**{name: one[name] for name in fields}, 'totalMinor': one['order'] and one['order']['totalMinor'],
                 **({'came': one['came']} if one.get('came') else {})} for one in found]
    document = {'calendar': report['calendar'], 'seed': report['seed'],
                'assumptions': [[line['name'], line['value']] for line in report['assumptions']], 'bookings': happened,
                **({'shares': [[line['part'], line['value']] for line in report['shares']]} if report.get('shares') else {})}
    return sha256(json.dumps(document, sort_keys=True, separators=(',', ':'), ensure_ascii=False).encode()).hexdigest()
