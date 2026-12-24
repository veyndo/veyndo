"""Decisions that meet: the same offer or take-over from several requests at once or after an interrupted one, another
card for a version that is on offer, and one id two shops use for different work."""
import copy
from concurrent.futures import ThreadPoolExecutor

from testing.reuse_shops import BASE, CARD, Shop, decided

COMPILE = '/api/merchant/commerce/models/compile'
HANDOVER = '/api/merchant/commerce/handover'
AT_ONCE = 8
# Requests that meet do not collide every time.
RUNS = 5


def together(work):
    """The answers of the same request sent several times at the same moment."""
    with ThreadPoolExecutor(AT_ONCE) as pool:
        return [answer.result() for answer in [pool.submit(work) for _ in range(AT_ONCE)]]


def bench(shop, manifest, version='1.0.0', title='Werkbankprüfung', card=None):
    """A reviewed version of another app of this shop, with the decisions that let it leave."""
    name = {locale: title for locale in manifest['name']}
    build = shop.imported({**copy.deepcopy(manifest), 'id': 'bench_check', 'version': version, 'name': name})
    shop.reviewed(build)
    decisions = decided(shop.preview('app', build['id'], version, card)['offer'])
    seen = shop.preview('app', build['id'], version, card, decisions)['offer']
    return build, decisions, seen['offerDigest']


def model(name, part=None):
    """A business model with one capability and, where named, a part of its own."""
    entries = [{'kind': 'capability', 'entryId': 'main', 'capability': 'orders.fulfilment', 'version': '^1.0.0'}]
    if part:
        entries.append({'kind': 'sub_model', 'instanceId': 'part', 'modelId': part, 'version': '^1.0.0', 'bindings': {}})
    return lambda version: {'id': name, 'version': version, 'parameters': {}, 'values': {}, 'entries': entries, 'exports': []}


def published(shop, *definitions):
    """Publishes the last of these models with the others as its parts."""
    root = definitions[-1]
    shop.call(COMPILE, {'rootId': root['id'], 'versionReq': '=' + root['version'], 'definitions': list(definitions)})


def one_offer(north, build, passed):
    """A version has one running offer, and its owner is never told that a change was made which others do not see."""
    bench_build, decisions, digest = bench(north, build['manifest'])
    offer = {'id': bench_build['id'], 'version': '1.0.0', 'seen': digest}
    stored = f"SELECT count(*) FROM shared_capabilities WHERE tenant='{north.id}' AND source_id='{bench_build['id']}'"
    for run in range(1, RUNS + 1):
        answers = together(lambda: north.offer('app', **offer, decisions=decisions))
        assert len({answer['id'] for answer in answers}) == 1 and north.server.sql(stored) == str(run), answers
        made = answers[0]
        if run < RUNS:
            north.call(f"{BASE}/{made['id']}/withdraw", {'approve': True})
    # A decision holds for its place, whatever the order they come in.
    assert len(decisions) > 1 and north.offer('app', **offer, decisions=decisions[::-1])['id'] == made['id']
    other = {**CARD, 'publisher': 'Werkstatt West', 'title': {'de-DE': 'Prüfung am Tisch'}}
    seen = north.preview('app', offer['id'], '1.0.0', other, decisions)['offer']
    refused = north.offer('app', offer['id'], '1.0.0', seen['offerDigest'], other, decisions, expected=409)
    assert 'withdraw that offer first' in refused['detail'], refused
    running = [o for o in north.call(BASE)['offers'] if o['sourceId'] == offer['id'] and o['state'] == 'shared']
    assert [(o['id'], o['publisher']) for o in running] == [(made['id'], CARD['publisher'])], running
    north.call(f"{BASE}/{made['id']}/withdraw", {'approve': True})
    changed = north.offer('app', offer['id'], '1.0.0', seen['offerDigest'], other, decisions)
    assert changed['id'] != made['id'], changed
    passed('one version has one running offer, also from several requests at once; another card needs the withdrawal of the first')
    return changed


def one_copy(server, offers, passed):
    """Several requests at once, or one after an attempt that lost its record, end with one copy and one record."""
    twin = Shop(server, 'twin', 'de-DE')
    for offer, inputs, other in offers:
        answers = together(lambda: twin.take(offer['id'], offer['digest'], inputs))
        assert len({(a['taken']['id'], a['taken']['targetId'], a['taken']['targetDigest']) for a in answers}) == 1, answers
        known = [t for t in twin.call(BASE)['taken'] if t['capability'] == offer['id']]
        assert [t['id'] for t in known] == [answers[0]['taken']['id']], known
        server.sql(f"DELETE FROM shared_capability_uses WHERE tenant='{twin.id}' AND capability='{offer['id']}'")
        # What arrived keeps its values, and the answer says that it was there.
        again = twin.take(offer['id'], offer['digest'], other)
        assert again['replayed'] is True, again
        assert again['taken']['targetDigest'] == known[0]['targetDigest'], (again, known)
        assert offer['id'] in {t['capability'] for t in twin.call(BASE)['taken']}
    passed('several take-overs at once, or one after an interrupted attempt, end with one copy and one origin record')


def one_owner(north, server, build, bench_offer, model_offer, passed):
    """The next version of an id replaces the one before, so an id belongs to one shop."""
    keeper = Shop(server, 'keeper', 'de-DE')
    keeper.take(bench_offer['id'], bench_offer['digest'])
    third = Shop(server, 'third', 'de-DE')
    # The third shop chose the name of the first; only the server knows that it is another one.
    card = {**CARD, 'publisher': 'Werkstatt West'}
    made, decisions, digest = bench(third, build['manifest'], '1.1.0', 'Andere Prüfung', card)
    foreign = third.offer('app', made['id'], '1.1.0', digest, card, decisions)
    refused = keeper.take(foreign['id'], foreign['digest'], expected=409)
    assert 'already has an app with the id bench_check' in refused['detail'], refused
    assert [t['version'] for t in keeper.call(BASE)['taken']] == ['1.0.0']
    published(keeper, model('device-care')('0.9.0'))
    refused = keeper.take(model_offer['id'], model_offer['digest'], {'charged_product': 'coat'}, expected=409)
    assert 'own model with the id device-care' in refused['detail'], refused
    assert 'device-care' in {s['id'] for s in keeper.call(BASE + '/sources')['sources']}
    # A part comes with its model. It stays the work of the shop that built it, also in the live shop.
    part, whole = model('bench-part')('1.0.0'), model('bench-whole', 'bench-part')('1.0.0')
    published(north, part, whole)
    north.call(BASE + '/reviews', {'kind': 'model', 'id': 'bench-whole', 'version': '1.0.0'})
    shared = north.share('model', 'bench-whole', '1.0.0')
    keeper.take(shared['id'], shared['digest'])
    bundle = keeper.call(HANDOVER + '/export', {'profileId': 'bench-whole', 'operatorApproved': True}, session=keeper.stage)
    keeper.call(HANDOVER + '/import', bundle)
    assert server.sql(f"SELECT count(*) FROM business_model_definitions WHERE tenant='{keeper.id}' AND model_id='bench-part'") == '1'
    own = {s['id'] for s in keeper.call(BASE + '/sources')['sources'] if s['kind'] == 'model'}
    assert own == {'device-care'}, own
    keeper.call(BASE + '/reviews', {'kind': 'model', 'id': 'bench-part', 'version': '1.0.0'})
    decisions = decided(keeper.preview('model', 'bench-part', '1.0.0')['offer'])
    seen = keeper.preview('model', 'bench-part', '1.0.0', decisions=decisions)['offer']
    refused = keeper.offer('model', 'bench-part', '1.0.0', seen['offerDigest'], decisions=decisions, expected=409)
    assert 'only the shop that built it' in refused['detail'], refused
    passed('an id belongs to one shop: neither a third shop nor another own model follows it, and a part is not offered as own work')
    after_a_move(north, keeper, third, part, shared, passed)


def after_a_move(north, keeper, third, part, shared, passed):
    """What was taken at another installation names an offer and an environment nobody knows here. The same content ties its
    id to the shop that offers it here; other content does not."""
    keeper.server.sql("UPDATE shared_capability_uses SET capability='elsewhere',environment='stage-elsewhere' "
                      f"WHERE tenant='{keeper.id}' AND name='bench-whole'")

    def offered(shop, version, *parts):
        published(shop, *parts, model('bench-whole', *(one['id'] for one in parts))(version))
        shop.call(BASE + '/reviews', {'kind': 'model', 'id': 'bench-whole', 'version': version})
        return shop.share('model', 'bench-whole', version)
    foreign = offered(third, '1.2.0')
    keeper.take(foreign['id'], foreign['digest'], expected=409)
    assert keeper.take(shared['id'], shared['digest'])['taken']['capability'] == shared['id']
    following = offered(north, '1.1.0', part)
    assert keeper.take(following['id'], following['digest'])['taken']['version'] == '1.1.0'
    refused = keeper.take(foreign['id'], foreign['digest'], expected=409)
    assert 'own model with the id bench-whole' in refused['detail'], refused
    passed('after a move the same content ties an id to the shop that offers it here, whose next version follows; a third shop stays refused')
