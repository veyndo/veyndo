"""Publishes what a shop sells and builds the cart lines that buy it, as the merchant and the storefront do.

`call(path, body, headers)` is the request function of the suite; it returns the decoded answer. An offer composed of built-in
models is sold as a whole; a built-in model alone is sold by the shop without publishing it, at the price of the product that
carries the name of its line.
"""
COMMERCE = '/api/merchant/commerce/'
HOLDS = '/store-api/commerce/capacity/'
# Profile, its line, what it promises and the subject the line stands for.
GOODS, ACCESS, SLOT, LOAN = 'physical-goods', 'digital-access', 'booking-capacity', 'rental'
USAGE, MARKET, SERVICE = 'usage-billing', 'marketplace', 'services'
LINES = {GOODS: 'goods-delivery', ACCESS: 'digital-unlock', SLOT: 'capacity-slot', LOAN: 'asset-loan', USAGE: 'usage-meter',
         SERVICE: 'service-milestone', 'subscription': 'sub-access', 'membership-access': 'member-tier-access', 'negotiated-deal': 'negotiated-quote'}
PLAIN = {'deliver', 'grant_access', 'reserve_window', 'loan_and_return'}


def _answers(expected):
    """Only a refusal is announced to the request function, so that one without this argument can be used too."""
    return {} if expected == 200 else {'expected': expected}


def part(profile, product, resource=None, tariff=None):
    """One built-in model of a composition: the product that prices its line and the pool it books."""
    line = LINES[profile]
    made = {'id': profile, 'version': '1.0.0', 'products': {line: product}}
    if resource:
        made['resources'] = [{'lineId': line, 'resourceKey': resource}]
    if tariff:
        made['tariffs'] = {line: tariff}
    return made


def one_line_model(call, auth, profile, name, texts=None):
    """Publish a model of the shop that promises what a built-in model does, under a name of its own; `texts` says how people read it."""
    line, promise, resource = BUILTIN[profile][0]
    stated = {'lineId': line, 'commitment': promise, 'charge': 'milestone' if promise == 'provide_service' else 'once', 'resourceType': resource, 'requiresSlot': False}
    definition = {'id': name, 'version': '1.0.0', 'parameters': {'commitments': {'valueType': 'array', 'required': True}}, 'values': {'commitments': [stated]},
                  'entries': [{'kind': 'capability', 'entryId': 'orders', 'capability': 'orders.fulfilment', 'version': '^1.0.0'}], 'exports': []}
    call(COMMERCE + 'models/compile', {'rootId': name, 'versionReq': '=1.0.0', 'definitions': [definition], **({'translations': texts} if texts else {})}, auth)
    return name


def named_part(name, profile, product=None):
    """A model of the shop as a part of a composition; `profile` is the built-in model it promises the same as."""
    return {'id': name, 'version': '1.0.0', **({'products': {LINES[profile]: product}} if product else {})}


def shared_part(goods, service):
    """The marketplace model of a composition: a partner delivers and the price is divided."""
    return {'id': MARKET, 'version': '1.0.0', 'products': {'partner-delivery': goods, 'partner-split': service}}


def after(first, then):
    """The relation that lets the part `then` wait for the part `first`."""
    return {'kind': 'depends_on', 'from': first, 'to': then}


def publish(call, auth, model, parts, version='1.0.0', relations=(), texts=None):
    """Review and publish a composition with the order of its parts and what buyers read; returns its plan and digest."""
    body = {'rootId': model, 'versionReq': '=' + version, 'definitions': [], 'composeProfiles': parts, 'relations': list(relations)}
    if texts:
        body['translations'] = texts
    preview = call(COMMERCE + 'models/compile', {**body, 'previewOnly': True}, auth)
    published = call(COMMERCE + 'models/compile', {**body, 'reviewedDigest': preview['reviewedDigest']}, auth)
    return {**published, 'id': f'offer:{model}@{version}', 'modelId': model, 'offerPlan': preview['offerPlan'], 'parts': parts}


def bind(call, auth, reference, sold, version='1.0.0', expected=200, **more):
    """An agreement the merchant binds by hand; records that name `reference` are written on it."""
    return call(COMMERCE + 'agreements', {
        'agreementId': reference, 'modelId': sold['modelId'], 'modelVersion': version, 'compiledDigest': sold['digest'],
        'openObligations': len(sold['offerPlan']['lines']), **more}, auth, **_answers(expected))


def hold(call, buyer, resource, window, quantity=1, expected=200):
    """Hold a window for the cart of `buyer`."""
    return call(HOLDS + 'reserve', {'resourceKey': resource, 'startsAt': window[0], 'endsAt': window[1], 'quantity': quantity}, buyer, **_answers(expected))


def _charge(line):
    kind = line['charge']
    if kind == 'recurring':
        return {'kind': 'recurring', 'period': line['period'], 'timing': line['timing']}
    if kind == 'milestone':
        return {'kind': 'milestone', 'schedule': 'acceptance'}
    if kind == 'usage':
        tariff = line.get('tariff') or {}
        return {'kind': 'metered', 'unit': tariff['unit'], 'included': tariff.get('includedUnits', 0), 'timing': line['timing']}
    return {'kind': 'once'}


def _subject(tenant, model, line, product, held):
    kind, key = line['resourceType'], line.get('resourceKey')
    source, resource, name = {
        'catalog_product': ('catalog', 'product', product),
        'capacity_window': ('inventory', 'window', f'alloc:{held}' if held else key or model),
        'entitlement': ('orders', 'entitlement', key or f"ent-{model}-{line['lineId']}"),
        'meter': ('orders', 'meter', key or f'meter-{model}'),
        'service_milestone': ('orders', 'service_milestone', key or line['lineId']),
        'agreement': ('orders', 'agreement', key or f'agr-{model}'),
    }[kind]
    return {'tenant': tenant, 'source': source, 'resourceType': resource, 'id': name, 'version': '1'}


def cart_line(tenant, offer, model, line, product, version=1, window=None, held=None, quantity=1):
    """The cart line that buys one line of an offer."""
    promise = line['commitment']
    commitment = {'kind': promise} if promise in PLAIN else {'kind': 'process_usage'} if promise == 'meter_usage' else {'kind': 'custom', 'code': promise}
    stated = {'lineId': line['lineId'], 'offerId': offer, 'offerVersion': version, 'subject': _subject(tenant, model, line, product, held),
              'commitment': commitment, 'charge': _charge(line)}
    if window:
        stated['term'] = {'startEpochSecs': window[0], 'endEpochSecs': window[1]}
    return {'referencedId': product, 'quantity': quantity, 'offer': stated}


def bought_lines(plan, taken=()):
    """The lines of an offer plan a buyer orders: what comes later is left out, and of each choice all but the parts `taken`."""
    absent = [*plan.get('later', []), *(one for group in plan.get('choices', []) for one in group if one not in taken)]
    return [line for line in plan['lines'] if not any(line['lineId'].startswith(one + ':') for one in absent)]


def cart_lines(call, buyer, tenant, sold, window=None, version=1, quantity=1, hold=hold, taken=()):
    """Every line of a composition for the cart of `buyer`, with the parts `taken` where it leaves a choice; the times it books
    are held for that cart first. A register passes its own `hold`, because a cashier holds a time for the open sale."""
    products = {f"{one['id']}:{line}": product for one in sold['parts'] for line, product in one.get('products', {}).items()}
    items, holds = [], {}
    groups = sold['offerPlan'].get('sameBooking', [])
    for line in bought_lines(sold['offerPlan'], taken):
        timed = line['resourceType'] == 'capacity_window'
        # Lines that use one booking are held once.
        booking = next((number for number, group in enumerate(groups) if line['lineId'] in group), line['lineId'])
        if timed and booking not in holds:
            holds[booking] = hold(call, buyer, line['resourceKey'], window, quantity)['id']
        held = holds[booking] if timed else None
        items.append(cart_line(tenant, sold['id'], sold['modelId'], line, products[line['lineId']], version, window if timed else None, held, quantity))
    return items


BUILTIN = {
    GOODS: [('goods-delivery', 'deliver', 'catalog_product')], ACCESS: [('digital-unlock', 'grant_access', 'entitlement')],
    SLOT: [('capacity-slot', 'reserve_window', 'capacity_window')], LOAN: [('asset-loan', 'loan_and_return', 'capacity_window')],
    USAGE: [('usage-meter', 'meter_usage', 'meter')], SERVICE: [('service-milestone', 'provide_service', 'service_milestone')],
    MARKET: [('partner-delivery', 'deliver', 'catalog_product'), ('partner-split', 'split_settlement', 'agreement')],
}
# The product number that sells a line of a built-in model other than goods.
NUMBERS = {ACCESS: f'ent-{ACCESS}-digital-unlock', USAGE: f'meter-{USAGE}', SERVICE: LINES[SERVICE], MARKET: f'agr-{MARKET}'}


def builtin_lines(tenant, profile, *products, window=None, **more):
    """The cart lines of a built-in model the shop sells as it is, one product per line; see `number` for lines other than goods."""
    items = []
    for (name, promise, kind), product in zip(BUILTIN[profile], products, strict=True):
        usage = {'charge': 'usage', 'timing': 'arrears', 'tariff': {'unit': 'unit'}}
        charge = {'meter_usage': usage, 'provide_service': {'charge': 'milestone'}}.get(promise, {'charge': 'once'})
        line = {'lineId': name, 'commitment': promise, 'resourceType': kind, **charge}
        items.append(cart_line(tenant, f'offer:{profile}', profile, line, product, window=window, **more))
    return items


def builtin_line(tenant, profile, product, window=None, **more):
    """The only cart line of a built-in model."""
    return builtin_lines(tenant, profile, product, window=window, **more)[0]


def number(profile):
    """The product number that sells the line of a built-in model."""
    return NUMBERS.get(profile, profile)
