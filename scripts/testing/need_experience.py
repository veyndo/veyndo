"""What failed stays as experience of the shop with its cost, changes its next plan, and a released build is taken back by its run."""
import copy
import json

from testing.app_approval import consent
from testing.need_development import quoting, rejected


def verify_experience(tools, owner, stage, built, need, person):
    call, sql, until, ended, run_of = (tools[k] for k in ('call', 'sql', 'until', 'ended', 'run_of'))
    ask, state, passed, decided = (tools[k] for k in ('ask', 'state', 'passed', 'decided'))
    shop, workspace, run = owner['x-tenant'], stage['x-tenant'], built['taskId']
    build = next(b for b in call('/api/developer', session=owner)['builds'] if b['id'] == built['development']['buildId'])

    def take_back(expected=200, session=owner, **changed):
        return call('/api/intelligence/autonomy.revert', {'approve': True, 'taskId': run, **changed}, session, expected, 'POST')

    def package():
        return next((p for p in call('/api/apps', session=owner)['packages'] if p['id'] == 'gift_station'), None)

    # 1. Release through the existing owners, then take the result back from its run.
    assert take_back()['skipped'] == [{'app': 'gift_station', 'reason': 'not_released'}]
    call(f"/api/developer/builds/{build['id']}/stage", {'approve': True, 'digest': build['digest']}, owner)
    changes = call(f'/api/environments/{workspace}/diff', session=owner)['changes']
    change = next(c for c in changes if c['key'] == 'app:gift_station')
    tools['release_ready'](owner, build)
    call(f'/api/environments/{workspace}/release', {'approve': True, 'selections': [{'key': change['key'], 'digest': change['digest']}]}, owner)
    assert package()['active'], package()
    take_back(400, approve=False)
    colleague = tools['member'](owner, ['assistant.use', 'catalog.read', 'catalog.write', 'settings.read', 'settings.write',
                                        'orders.read', 'knowledge.read', 'apps.read'])
    take_back(403, colleague)
    assert package()['active']
    assert take_back()['reverted'] == ['app.gift_station']
    assert not package()['active'] and run_of(owner, run)['development']['revertedAt'], package()
    assert take_back()['skipped'][0]['reason'] == 'already_off'
    newer = copy.deepcopy(build['manifest'])
    newer['version'] = '9.0.0'
    # A person saves the later version by hand; it needs its reviews like the first one.
    call('/api/apps', consent({'manifest': newer}), owner, 409)
    tools['release_ready'](owner, call('/api/developer/import', {'environment': workspace, 'prompt': 'Later version', 'summary': newer['name'],
                                                                 'manifest': newer}, owner))
    call('/api/apps', consent({'manifest': newer}), owner)
    assert take_back()['skipped'][0]['reason'] == 'changed_since' and package()['active'], package()
    passed('a released build goes back out of the live shop through its run; a later version stays, and the right to manage apps is needed')

    # 2. A rejected build is kept with its cost and without the words of the merchant.
    state['extension'] = rejected()
    first = ask(owner, need)
    decided(first, 'build', {'kind': 'develop', 'app': 'shelf_labels'})
    call(f"/api/agent/runs/{first['taskId']}/develop", {'revision': first['revision'], 'approve': True, 'environment': workspace}, owner)
    failed = ended(owner, first['taskId'])
    assert failed['state'] == 'failed' and failed['error']['status'] == 400, failed
    assert failed['development']['failedAttempts'] == 1 and failed['cost']['modelCalls'] > first['cost']['modelCalls'], failed
    row = json.loads(sql(f"SELECT row_to_json(f) FROM failed_builds f WHERE tenant='{shop}'"))
    assert (row['app'], row['status'], row['run_id']) == ('shelf_labels', 400, first['taskId']), row
    assert row['cost']['modelCalls'] >= 1 and row['cost']['inputTokens'] >= 100, row
    assert not any(b['app'] == 'shelf_labels' for b in call('/api/developer', session=owner)['builds'])

    def experience(session, query):
        return call('/api/knowledge/domains/search', {'domain': 'experience', 'query': query}, session)

    def known():
        value = experience(owner, 'Failed build of the app shelf_labels')
        return any(s.get('origin') == {'kind': 'build', 'id': row['id']} for s in value['sources']) and value

    found = until(known, 'the failed build becomes experience')
    told = found['recentAttempts']
    assert any(a['ended'] == 'buildFailed' and a['app'] == 'shelf_labels' and a['modelCalls'] >= 1 for a in told), told
    assert {'refused', 'cancelled'} <= {a['ended'] for a in told}, told
    kept = sql(f"SELECT coalesce(string_agg(content||title,' '),'') FROM knowledge_documents WHERE tenant='{shop}' AND origin_kind IN ('run','build')")
    kept += json.dumps(row) + json.dumps(told) + sql(f"SELECT coalesce(string_agg(data::text,' '),'') FROM outbox WHERE tenant='{shop}' AND kind='intelligence.build.failed'")
    assert 'shelf_labels' in kept
    for word in (*person.split(), 'warehouse', 'Print a label per shelf'):
        assert word.lower() not in kept.lower(), word
    passed('a rejected build, refused needs and cancelled runs are experience with their cost; no words of the merchant are kept')

    # 3. The same need is answered differently in this shop and unchanged in another one.
    second = ask(owner, need)
    verdict = decided(second, 'refuse', {'kind': 'none'})
    assert verdict['refusal'] == 'notPossible' and 'rejected' in verdict['reason'], verdict
    assert any(a['app'] == 'shelf_labels' for a in state['plans'][-1]['seen']['attempts']), state['plans'][-1]['seen']
    assert decided(ask(stage, need), 'refuse', {'kind': 'none'})
    other, _ = tools['account']('elsewhere')
    elsewhere = ask(other, need)
    decided(elsewhere, 'build', {'kind': 'develop', 'app': 'shelf_labels'})
    assert not state['plans'][-1]['seen']['attempts'], state['plans'][-1]['seen']
    assert not experience(other, 'shelf_labels').get('recentAttempts')
    passed('the next plan of the shop and of its private workspace reads the failed attempt and decides otherwise; another shop never sees it')

    # 4. A failed attempt in App Studio counts the same.
    empty = {**{k: build['manifest'][k] for k in ('coreApi', 'runtime', 'name', 'permissions')}, 'id': 'studio_labels', 'version': '0.1.0',
             'entities': [], 'views': [], 'surfaces': [], 'actions': [], 'slots': [], 'settings': []}
    call('/api/developer/generate', {'environment': workspace, 'prompt': f'Labels for {person}', 'mode': 'compose', 'manifest': empty,
                                     'inference': {'provider': 'openai', 'model': 'synthetic-model'}}, owner, 400)
    row = json.loads(sql(f"SELECT row_to_json(f) FROM failed_builds f WHERE tenant='{shop}' AND app='studio_labels'"))
    assert row['run_id'] is None and row['cost']['models'] and person not in json.dumps(row), row
    state['extension'] = quoting(person)
    empty['id'] = 'quoted_labels'
    call('/api/developer/generate', {'environment': workspace, 'prompt': 'Labels', 'mode': 'compose', 'manifest': empty,
                                     'inference': {'provider': 'openai', 'model': 'synthetic-model'}}, owner, 400)
    kept = sql(f"SELECT row_to_json(f) FROM failed_builds f WHERE tenant='{shop}' AND app='quoted_labels'")
    assert 'expected a boolean' in kept and not any(word in kept for word in person.split()), kept
    state['extension'] = rejected()
    passed('a rejected version in App Studio is kept the same way, without a value the model quoted')

    # 5. What appeared since the plan is not built again.
    stage_there = call('/api/environments', {'name': 'Elsewhere'}, other)['id']
    installed = json.loads(json.dumps(build['manifest']).replace('gift_station', 'shelf_labels'))
    call('/api/apps', consent({'manifest': installed}), other)
    before = state['calls'].count('build')
    call(f"/api/agent/runs/{elsewhere['taskId']}/develop", {'revision': elsewhere['revision'], 'approve': True, 'environment': stage_there}, other)
    value = ended(other, elsewhere['taskId'])
    assert value['state'] == 'ready' and value['development']['outcome'] == 'exists', value
    assert value['development']['entry'] == 'app.shelf_labels' and state['calls'].count('build') == before, value
    passed('an app installed between plan and approval ends the run with that entry and without a model call')
