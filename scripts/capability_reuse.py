#!/usr/bin/env python3
"""A capability one shop built, reviewed and released is found by another shop in its own language and taken over.

Two shops over HTTP with real workers, PostgreSQL and Qdrant. The models are recorded: the planner answers from the
index the server disclosed and the embedding model knows a few concepts in four languages, so neither is measured here.
Every request to a model is counted; the shop that takes a capability over causes none that writes code."""
import copy
import json
import os
import urllib.request

from testing.reuse_checks import app_plants, flow_story, model_story, partner_story
from testing.reuse_conflicts import one_copy, one_offer, one_owner
from testing.reuse_contracts import contract_story
from testing.reuse_models import Models
from testing.reuse_shops import BASE, CARD, Installation, Shop, decided, held, until

STATION = 'Unsere Packstation braucht eine Checkliste für Geschenkbestellungen'
IN_SPANISH = 'Necesitamos una lista de comprobación para embalar pedidos de regalo'
UNRELATED = 'Queremos cobrar el calor de la caldera por horas'
WORK = {'app': 'gift_station', 'brief': 'Keep one checklist per gift order with its order and a done flag.'}
PERSON = 'Annabelle Privatgast'


def passed(text):
    print('PASS ' + text, flush=True)


def vectors(offer=None):
    """What the vector index holds about shared capabilities: every payload of their collections."""
    base = os.environ['QDRANT_URL'].rstrip('/')

    def read(path, body=None):
        request = urllib.request.Request(base + path, data=None if body is None else json.dumps(body).encode(),
                                         headers={'Content-Type': 'application/json'})
        with urllib.request.urlopen(request, timeout=30) as response:
            return json.load(response)['result']

    names = [c['name'] for c in read('/collections')['collections'] if c['name'].startswith('veyndo_shared_')]
    points = [p['payload'] for name in names for p in read(f'/collections/{name}/points/scroll', {'limit': 1000, 'with_payload': True})['points']]
    return [p for p in points if offer is None or p['object_id'] == offer]


def indexed(server, offer, state='published'):
    until(lambda: server.sql(f"SELECT index_state FROM shared_capabilities WHERE id='{offer}'") == state, ('offer is ' + state, offer))


def built_and_offered(north, models):
    """The first shop describes a need, has it built, reviews the version and decides what leaves."""
    run = north.ask(STATION)
    assert run['preview']['verdict']['kind'] == 'build', run['preview']['verdict']
    build = north.develop(run['taskId'])
    assert models.wrote_code() == 1, models.calls
    version = build['version']
    own = north.call(BASE + '/sources')['sources']
    assert {'kind': 'app', 'id': build['id'], 'version': version, 'name': 'gift_station', 'title': build['manifest']['name']} in own, own
    first = north.preview('app', build['id'], version)
    assert first['offer']['digest'] == build['digest'] and not first['reviews']['releasable'], first['reviews']
    # Sentences wait for a word of the owner; names of fields and short labels do not.
    texts = {'/actions/0/description', '/actions/1/description', '/intelligence/description'}
    assert held(first['offer']) == {(place, 'freeText') for place in texts}, first['offer']['findings']
    decisions = decided(first['offer'])
    seen = north.preview('app', build['id'], version, decisions=decisions)
    north.offer('app', build['id'], version, seen['offer']['offerDigest'], decisions=decisions, expected=409)
    north.reviewed(build)
    seen = north.preview('app', build['id'], version, decisions=decisions)
    assert seen['reviews']['releasable'] and [r['state'] for r in seen['reviews']['reviews']].count('passed') >= 4, seen['reviews']
    digest = seen['offer']['offerDigest']
    north.offer('app', build['id'], version, digest, decisions=decisions, approve=False, expected=400)
    north.offer('app', build['id'], version, '0' * 64, decisions=decisions, expected=409)
    # The preview shows every field of the definition that leaves, with its value.
    shown = {field['pointer'] for field in seen['offer']['leaving']}
    assert {'/id', '/license'} <= shown | {'/license'} and '/entities/0/name' in shown and '/card/publisher' in shown, shown
    key = north.call('/api/workspace/integrations', {'name': 'Offers', 'expiresInDays': 1,
                                                     'permissions': ['apps.manage', 'apps.read', 'developer.manage', 'developer.read']})['key']
    north.offer('app', build['id'], version, digest, decisions=decisions, expected=403,
                session={**north.session, 'Authorization': 'Bearer ' + key})
    # The check of the texts says which of them names a customer, so it needs the right to read customers.
    blind = north.call(BASE + '/preview', {'kind': 'app', 'id': build['id'], 'version': version, 'card': CARD}, expected=403,
                       session={**north.session, 'Authorization': 'Bearer ' + key})
    assert blind['scope'] == 'customers.read', blind
    made = north.offer('app', build['id'], version, digest, decisions=decisions)
    assert made['digest'] == build['digest'], made
    again = north.offer('app', build['id'], version, digest, decisions=decisions)
    assert again['id'] == made['id'], (made, again)
    passed('a version leaves the shop only after its five reviews, a look at every field and the decision of a signed-in person')
    return build, made


def reused(north, south, server, models, build, made):
    """The second shop asks in Spanish and gets the same version, released through its own reviews."""
    indexed(server, made['id'])
    before = models.wrote_code()
    page = south.found(IN_SPANISH)
    assert [m['availability'] for m in page['modules']] == [] and [s['id'] for s in page['shared']] == [made['id']], page
    entry = page['shared'][0]
    assert entry['digest'] == build['digest'] and entry['publisher'] == CARD['publisher'], entry
    assert north.found(STATION)['shared'] == [], 'A shop is not offered its own work'
    assert south.found(UNRELATED)['shared'] == [], 'A need the offer does not meet finds it'
    run = south.ask(IN_SPANISH)
    found = run['preview']['verdict']
    assert (found['kind'], found['nextStep']) == ('reuse', {'kind': 'reuse', 'capability': made['id']}), found
    assert found['entries'][0]['title'] == CARD['title']['en-GB'] and found['entries'][0]['availability'] == 'shared', found
    detail = south.call(f"{BASE}/{made['id']}")
    assert detail['document']['id'] == 'gift_station' and detail['offer']['digest'] == build['digest'], detail['offer']
    south.take(made['id'], '0' * 64, expected=409)
    south.take(made['id'], build['digest'], expected=404, environment=north.environment)
    taken = south.take(made['id'], build['digest'])['taken']
    assert south.take(made['id'], build['digest'])['replayed'] is True
    # A version of an app exists once per shop: from another environment the answer names the one that has it.
    other = south.call('/api/environments', {'name': 'Segundo taller'})['id']
    there = south.take(made['id'], build['digest'], environment=other)
    assert there['replayed'] is True and there['taken'] == {**taken, 'takenAt': there['taken']['takenAt']}, there
    mine = south.build(taken['targetId'])
    assert (mine['digest'], mine['environment'], mine['state']) == (build['digest'], south.environment, 'draft'), mine
    assert mine['id'] != build['id'] and mine['manifest'] == build['manifest'], mine
    assert mine['origin'] == 'shared', mine
    # It starts without a review here and reaches the live shop on the same way as a version built here.
    south.call(f"/api/developer/builds/{mine['id']}/stage", {'approve': True, 'digest': mine['digest']})
    changes = south.call(f'/api/environments/{south.environment}/diff')['changes']
    change = next(c for c in changes if c['key'] == 'app:gift_station')
    release = {'approve': True, 'selections': [{'key': change['key'], 'digest': change['digest']}]}
    south.call(f'/api/environments/{south.environment}/release', release, 409)
    south.reviewed(mine)
    south.release(mine)
    live = next(p for p in south.call('/api/apps')['packages'] if p['id'] == 'gift_station')
    assert live['active'] and live['version'] == build['version'], live
    assert models.wrote_code() == before, models.calls
    # It is not the work of this shop, so this shop cannot offer it.
    assert 'gift_station' not in {s['name'] for s in south.call(BASE + '/sources')['sources']}
    card = {**CARD, 'title': {'es-ES': 'Lista de regalo'}}
    decisions = decided(south.preview('app', mine['id'], mine['version'], card)['offer'])
    seen = south.preview('app', mine['id'], mine['version'], card, decisions)['offer']
    refused = south.offer('app', mine['id'], mine['version'], seen['offerDigest'], card, decisions, 409)
    assert 'only the shop that built it' in refused['detail'], refused
    # What the shop has now comes before what others offer.
    page = south.found(IN_SPANISH)
    assert page['shared'] == [] and south.ask(IN_SPANISH)['preview']['verdict']['kind'] == 'use', page
    assert models.wrote_code() == before, models.calls
    passed('the other shop asks in Spanish, is told to reuse, takes the same digest over and releases it after its own five reviews; no model wrote code for it')


def triaged(server, models, made):
    """App Studio compares a brief with the same index before it writes anything."""
    east = Shop(server, 'east', 'es-ES')
    before = models.wrote_code()
    models.triage = {**models.triage, 'answer': 'exists', 'kind': 'none', 'entry': 'shared.' + made['id']}
    try:
        told = east.call('/api/developer/generate', {'environment': east.environment, 'prompt': IN_SPANISH, 'references': [],
                                                     'inference': {'provider': 'openai'}})
    finally:
        models.triage = {**models.triage, 'answer': 'build', 'kind': 'records', 'entry': ''}
    assert told['outcome'] == 'exists' and told['entry']['id'] == 'shared.' + made['id'], told
    assert told['entry']['availability'] == 'shared' and models.wrote_code() == before, told
    assert f"shared.{made['id']} (shared)" in models.triaged[-1], models.triaged[-1][:400]
    passed('App Studio names the offer of the other shop instead of writing the extension again')


def role_sees_its_own_rows(server, north, south, west):
    """The policies hold for the restricted database role a production server uses: a shop reads and writes its own rows."""
    role = 'reuse_' + os.urandom(6).hex()
    tables = ('shared_capabilities', 'shared_capability_reviews', 'shared_capability_uses')

    def inside(shop, statement):
        return server.sql(f"BEGIN; SET LOCAL ROLE {role}; SET LOCAL rac.system='off'; SET LOCAL rac.tenant='{shop}'; {statement}; ROLLBACK;")

    server.sql(f"CREATE ROLE {role} NOLOGIN NOSUPERUSER NOBYPASSRLS; GRANT USAGE ON SCHEMA public TO {role}; GRANT SELECT, INSERT, UPDATE ON {', '.join(tables)} TO {role};")
    try:
        for table, owner in zip(tables, (north, north, south)):
            assert int(inside(owner.id, f'SELECT count(*) FROM {table}')) > 0, table
            for other in (west.id, ''):
                assert inside(other, f'SELECT count(*) FROM {table}') == '0', (table, other)
        ended = "WITH ended AS (UPDATE shared_capabilities SET index_state='removed' RETURNING tenant) SELECT count(*) FROM ended"
        assert inside(west.id, ended) == '0' and int(inside(north.id, ended)) > 0
    finally:
        server.sql(f'DROP OWNED BY {role}; DROP ROLE {role};')


def isolated(north, south, server, models, made, secret):
    """What a shop did not offer cannot be told from what does not exist, and nothing says whose an offer is."""
    west = Shop(server, 'west', 'en-GB')
    refusals = []
    for id in ('00000000-0000-0000-0000-000000000000', secret['id'], 'no-such-offer'):
        refusals.append(west.call(f'{BASE}/{id}', expected=404))
        refusals.append(west.take(id, 'a' * 64, expected=404))
    own = north.call(f"{BASE}/{made['id']}", expected=404)
    texts = {json.dumps({k: v for k, v in r.items() if k not in ('instance', 'requestId')}, sort_keys=True) for r in [*refusals, own]}
    assert len(texts) == 1, texts
    everything = [west.found(IN_SPANISH), west.found('gift_station'), west.found(secret['app']), west.call(BASE),
                  west.call('/api/apps/system-index?availability=shared'), west.call(f"{BASE}/{made['id']}"),
                  west.call(f"/api/apps/system-index?module=shared.{made['id']}")]
    for id in (north.id, north.person, north.email, north.environment, secret['id'], secret['app'], secret['digest']):
        assert id not in json.dumps(everything), (id, everything)
    assert everything[3] == {'offers': [], 'taken': []}, everything[3]
    reader = west.member(['apps.read'])
    assert west.call(BASE, session=reader) == {'offers': [], 'taken': []}
    west.take(made['id'], made['digest'], expected=403, session=reader)
    blind = west.member(['assistant.use', 'catalog.read', 'orders.read', 'knowledge.read', 'apps.read', 'developer.read'])
    plans = len(models.plans)
    run = west.call('/api/agent/chat', {'message': IN_SPANISH, 'background': True, 'conversationId': None,
                                        'inference': {'provider': 'openai'}}, session=blind)
    until(lambda: west.call('/api/agent/runs/' + run['run']['taskId'], session=blind)['state'] in ('ready', 'failed'), 'the run ends')
    assert models.plans[plans]['shared'] == [], 'A person who may not take an offer over is told about it'
    payloads = vectors()
    assert payloads and all(set(p) == {'object_id', 'model', 'digest'} for p in payloads), payloads
    role_sees_its_own_rows(server, north, south, west)
    passed('unknown, unshared and own ids get the same answer; no name, id or count of another shop appears anywhere')


def unreadable(server, made):
    """A shop whose main language the texts lack is not offered the version and is told why it cannot take it."""
    ouest = Shop(server, 'ouest', 'fr-FR')
    assert ouest.found(IN_SPANISH)['shared'] == [], 'A shop is offered texts it cannot show'
    assert ouest.call(f"{BASE}/{made['id']}")['offer']['languages'] == ['de-DE', 'en-GB', 'es-ES']
    assert 'main language' in ouest.take(made['id'], made['digest'], expected=409)['detail']
    passed('a version without the main language of a shop is not offered to it, and taking it over names the reason')


def withdrawn(north, south, server, models, build, made):
    """The owner ends the offer: nobody new gets it, whoever has it is told and keeps working."""
    south.call(f"{BASE}/{made['id']}/withdraw", {'approve': True}, 404)
    north.call(f"{BASE}/{made['id']}/withdraw", {'approve': False}, 400)
    key = north.call('/api/workspace/integrations', {'name': 'Offers', 'expiresInDays': 1, 'permissions': ['apps.manage', 'apps.read']})['key']
    north.call(f"{BASE}/{made['id']}/withdraw", {'approve': True}, 403, session={**north.session, 'Authorization': 'Bearer ' + key})
    assert [t['withdrawn'] for t in south.call(BASE)['taken']][0] is False
    north.call(f"{BASE}/{made['id']}/withdraw", {'approve': True})
    north.call(f"{BASE}/{made['id']}/withdraw", {'approve': True}, 404)
    indexed(server, made['id'], 'removed')
    assert vectors(made['id']) == [], 'The vector index still holds a withdrawn offer'
    late = Shop(server, 'late', 'es-ES')
    assert late.found(IN_SPANISH)['shared'] == []
    gone = late.take(made['id'], made['digest'], expected=404)
    unknown = late.take('no-such-offer', made['digest'], expected=404)
    assert gone['detail'] == unknown['detail'], (gone, unknown)
    assert late.ask(IN_SPANISH)['preview']['verdict']['kind'] == 'build', 'A withdrawn offer is still proposed'
    notice = next(t for t in south.call(BASE)['taken'] if t['capability'] == made['id'])
    assert notice['withdrawn'] is True and notice['publisher'] == CARD['publisher'], notice
    live = next(p for p in south.call('/api/apps')['packages'] if p['id'] == 'gift_station')
    assert live['active'], live
    row = south.call('/api/apps/gift_station/actions/save_entries', {'id': 'one', 'revision': 0, 'fields': {
        'product_id': 'coat', 'title': {'es-ES': 'Comprobar'}}})
    assert row, row
    passed('a withdrawn version is offered to nobody; the shop that uses it is told and its app keeps answering')
    # Offered again, the same version needs no second copy, and the notice ends.
    again = north.share('app', build['id'], build['version'])
    assert again['id'] != made['id'] and again['digest'] == made['digest'], again
    kept = south.take(again['id'], again['digest'])
    assert kept['replayed'] is True and kept['taken']['targetId'] == notice['targetId'], kept
    assert [(t['capability'], t['withdrawn']) for t in south.call(BASE)['taken'] if t['kind'] == 'app'] == [(again['id'], False)]
    # A shop with its own app of this id keeps it apart from the foreign one.
    late.imported({**build['manifest'], 'version': '0.0.9', 'name': {'es-ES': 'Mi estación'}})
    refused = late.take(again['id'], again['digest'], expected=409)
    assert 'already has an app with the id gift_station' in refused['detail'], refused
    passed('the same version offered again is recognised where it already is, and never mixes with an own app of the same id')


def main():
    models = Models(WORK)
    try:
        with Installation('capability-reuse', {
                'OLLAMA_URL': models.origin, 'OPENAI_BASE_URL': models.origin + '/v1', 'OPENAI_API_KEY': 'synthetic-reuse',
                'EMBEDDING_MODEL': 'synthetic-reuse-' + os.urandom(4).hex(), 'EMBEDDING_MODEL_REVISION': '0'}) as server:
            north, south = Shop(server, 'north', 'de-DE', 'Theodora Werkmeister'), Shop(server, 'south', 'es-ES')
            north.customer(PERSON, 'annabelle@privatgast.example.test')
            build, made = built_and_offered(north, models)
            secret = app_plants(north, copy.deepcopy(build['manifest']), PERSON, passed)
            reused(north, south, server, models, build, made)
            triaged(server, models, made)
            flow = flow_story(north, south, server, PERSON, indexed, passed)
            model = model_story(north, south, server, indexed, passed)
            partner_story(north, south, indexed, passed)
            contract_story(north, server, passed)
            isolated(north, south, server, models, made, secret)
            unreadable(server, made)
            withdrawn(north, south, server, models, build, made)
            bench = one_offer(north, build, passed)
            one_copy(server, [(bench, {}, {}), (flow, {'group': 'business'}, {'group': 'consumer'}),
                              (model, {'charged_product': 'coat'}, {'charged_product': 'coat'})], passed)
            one_owner(north, server, build, bench, model, passed)
            assert models.wrote_code() == 1, models.calls
            print(json.dumps({'suite': 'capability_reuse', 'liveModel': False, 'paidCalls': 0, 'codeCalls': models.wrote_code(),
                              'shared': [made['digest'], flow['digest'], model['digest']]}))
    finally:
        models.stop()


if __name__ == '__main__':
    main()
