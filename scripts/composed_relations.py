#!/usr/bin/env python3
"""The relations between the parts of one offer over HTTP, from the model to the last bill: what the shop says about them, what an order of the offer promises, and what starts, ends and is paid with them; synthetic data only."""
from concurrent.futures import ThreadPoolExecutor
from itertools import permutations
import json

import agreed_terms as base
from agreed_terms import check, request
from testing.published_sale import ACCESS, COMMERCE, GOODS, LOAN, SERVICE, SLOT, USAGE

MODELS = ['b2b-contract', SLOT, 'combined-messdienst', ACCESS, 'marketplace', 'membership-access', 'negotiated-deal', GOODS, LOAN, SERVICE, 'subscription', USAGE]


def couple(first, then, anchor='after_start', offset=0):
    return {'kind': 'temporal_coupling', 'from': first, 'to': then, 'temporalAnchor': anchor, 'offsetSecs': offset}


def ends(first, then, policy='terminate'):
    return {'kind': 'compensates_with', 'from': first, 'to': then, 'compensationPolicy': policy}


def when(first, condition, then):
    return {'kind': 'conditional', 'from': first, 'to': then, 'condition': condition}


def together(first, then, resource):
    return {'kind': 'shared_resource', 'from': first, 'to': then, 'resourceKey': resource}


def bill(first, then, shares=(), group='bill'):
    return {'kind': 'shared_settlement', 'from': first, 'to': then, 'settlementGroup': group, **({'shares': list(shares)} if shares else {})}


def plain(kind, first, then):
    return {'kind': kind, 'from': first, 'to': then}


def compose(shop, model, parts, relations, expected=200, **more):
    return request(COMMERCE + 'models/compile', {
        'rootId': model, 'versionReq': '=1.0.0', 'definitions': [], 'composeProfiles': parts, 'relations': relations, **more}, shop.auth, expected)


def judged(shop, relations, parts=None, expected=200):
    """What the shop says about relations: between parts as a composition takes them, or between the models it sells."""
    names = sorted({name for one in relations for name in (one['from'], one['to'])})
    asked = {'graph': {'instances': names, 'relations': relations}, **({'composeProfiles': parts} if parts else {})}
    return request(COMMERCE + 'models/relations/validate', asked, shop.auth, expected)


def one_judgement(shop):
    """Whatever a merchant states about two of the built-in models, the check says what publishing does with it."""
    share = {'partyId': 'service-partner', 'role': 'service', 'shareBps': 1500}
    statements = [
        lambda a, b: plain('depends_on', a, b), lambda a, b: plain('parallel', a, b), lambda a, b: plain('alternative', a, b),
        *(lambda a, b, condition=condition: when(a, condition, b) for condition in ('started', 'returned', 'damaged', 'fulfilled', 'approved')),
        lambda a, b: together(a, b, 'machine'), lambda a, b: bill(a, b), lambda a, b: bill(a, b, [share]),
        *(lambda a, b, policy=policy: ends(a, b, policy) for policy in ('terminate', 'cascade', 'keep')),
        *(lambda a, b, moment=moment: couple(a, b, *moment) for moment in (('after_start', 0), ('after_start', 60), ('after_completion', 0), ('before_end', 60))),
    ]

    def compare(pair):
        parts = [{'id': name, 'version': '1.0.0', **({'resources': [{'lineId': line, 'resourceKey': 'machine'}]} if line else {})}
                 for name in pair for line in [{LOAN: 'asset-loan', SLOT: 'capacity-slot'}.get(name)]]
        found = []
        for state in statements:
            relation = state(*pair)
            answer = judged(shop, [relation], parts)
            preview = compose(shop, 'pair', parts, [relation], 200 if answer['publishable'] else 400, previewOnly=True)
            [row] = answer['relations']
            if answer['publishable']:
                assert preview['relations'] == answer['relations'] and row['carriedOut'] and 'code' not in row, (answer, preview)
                assert all(preview[name] == answer[name] for name in ('implied', 'choices', 'later')), (answer, preview)
            else:
                [error] = preview['errors']
                assert not row['carriedOut'] and row['code'] in [one['code'] for one in error['reasons']], (answer, preview)
                assert row['reason'] in error['detail'] and all(one['reason'] in error['detail'] for one in error['reasons']), (answer, preview)
            found.append((relation['kind'], row.get('code')))
        return found

    with ThreadPoolExecutor(8) as pool:
        found = [one for rows in pool.map(compare, permutations(MODELS, 2)) for one in rows]
    assert len(found) == 132 * len(statements), len(found)
    carried = {kind: sum(1 for stated, code in found if stated == kind and code is None) for kind in sorted({kind for kind, _ in found})}
    offered = {row['kind']: row['carriedOut'] for row in judged(shop, [])['kinds']}
    assert offered == {kind: amount > 0 for kind, amount in carried.items()}, (offered, carried)
    check(f'For {len(found)} statements about two built-in models the check says what the preview does with them; accepted: {json.dumps(carried)}')


def main():
    server = base.Server()
    try:
        shop = base.Shop('related')
        one_judgement(shop)
    finally:
        server.close()
    print('PASS composed relations')


if __name__ == '__main__':
    main()
