"""A build a verdict proposed runs inside its agent run: personal approval, pause, resume, shop stop, a killed worker and the daily AI limit."""
import json
import time

from testing.runtime import ROOT


def extension():
    """A valid answer of the extension author: one private record per product with its entry form."""
    name = {'en-GB': 'Gift checklist', 'de-DE': 'Geschenk-Checkliste'}
    entity = json.loads((ROOT / 'extensions/apps/product-advisor/manifest.json').read_text())['entities'][0]
    entity['publicRead'] = False
    return {'summary': name, 'manifest': {'name': name, 'entities': [entity], 'settings': [], 'placements': [
        {'location': 'admin.product.tab', 'entity': entity['name'], 'label': name, 'saveLabel': name}]}}


def rejected():
    """The same answer with a constraint the server does not admit."""
    value = extension()
    value['manifest']['entities'][0]['fields'][1]['validation'] = {'required': True}
    return value


def quoting(person):
    """The same answer with a value of the wrong type that repeats what a person said, in quotes."""
    value = extension()
    value['manifest']['entities'][0]['fields'][1]['required'] = f'for "{person}" only'
    return value


def verify_development(tools, owner, stage, station, worker, need):
    call, sql, until, ended, run_of = (tools[k] for k in ('call', 'sql', 'until', 'ended', 'run_of'))
    state, passed = tools['state'], tools['passed']
    shop, workspace = owner['x-tenant'], stage['x-tenant']
    state['extension'] = extension()

    def develop(run, expected=200, session=owner, **changed):
        body = {'revision': run_of(owner, run)['revision'], 'approve': True, 'environment': workspace, **changed}
        return call(f'/api/agent/runs/{run}/develop', {k: v for k, v in body.items() if v is not None}, session, expected)

    def control(run, action):
        return call(f'/api/agent/runs/{run}/{action}', {'revision': run_of(owner, run)['revision'], 'approve': True}, owner)

    def builds():
        return call('/api/developer', session=owner)['builds']

    def calls():
        """Model calls that wrote an extension; each follows one that compared the brief with the index."""
        return state['calls'].count('build')

    def attempts():
        return int(sql(f"SELECT coalesce(sum(attempts),0) FROM tenant_ai_usage WHERE tenant='{shop}'"))

    def held(run):
        """Approves a build whose model call is on its way."""
        state['hold'].clear()
        state['reached'].clear()
        develop(run)
        assert state['reached'].wait(20), 'the build never reached the model'

    # 1. Who may approve, and what exactly.
    run = station['taskId']
    develop(run, 409, revision=station['revision'] + 5)
    develop(run, 400, approve=False)
    develop(run, 400, environment=None)
    foreign, _ = tools['account']('foreign')
    foreign_stage = call('/api/environments', {'name': 'Foreign'}, foreign)['id']
    develop(run, 404, environment=foreign_stage)
    develop(run, 403, session=tools['member'](owner, ['assistant.use', 'catalog.read', 'orders.read', 'knowledge.read',
                                                      'apps.read', 'developer.read', 'developer.manage']))
    develop(run, 403, session=tools['member'](owner, ['assistant.use', 'catalog.read', 'orders.read', 'knowledge.read']))
    key = call('/api/workspace/integrations', {'name': 'Development key', 'expiresInDays': 1, 'permissions': [
        'assistant.use', 'catalog.read', 'orders.read', 'knowledge.read', 'developer.read', 'developer.manage']}, owner)['key']
    develop(run, 403, session={**owner, 'Authorization': 'Bearer ' + key})
    develop(run, 404, session=foreign)
    assert run_of(owner, run)['state'] == 'ready' and run_of(owner, run)['development'] is None and not calls() and not builds()
    passed('only the person who asked approves the proposed work, at its revision, in a private workspace of the same shop')

    # 2. Pause between the build and the end of the run.
    before = attempts()
    held(run)
    status = run_of(owner, run)
    assert status['state'] == 'running' and status['development'] == {
        'app': 'gift_station', 'environment': workspace, 'failedAttempts': 0}, status
    # A worker of the previous release takes queued runs by this column and would answer the need again.
    assert sql(f"SELECT run_after='infinity' FROM tasks WHERE tenant='{shop}' AND id='{run}'") == 't'
    assert develop(run)['replayed'] is True
    control(run, 'pause')
    state['hold'].set()
    paused = ended(owner, run)
    assert paused['state'] == 'paused' and paused['development']['outcome'] == 'build', paused
    control(run, 'resume')
    built = ended(owner, run)
    assert built['state'] == 'ready' and not built['approvalRequired'], built
    assert calls() == 1 and attempts() == before + 2, (calls(), before, attempts())
    result = built['development']
    saved = [b for b in builds() if b['id'] == result['buildId']]
    assert len(saved) == len(builds()) == 1 and saved[0]['digest'] == result['digest'], builds()
    assert (saved[0]['environment'], saved[0]['state'], saved[0]['origin']) == (workspace, 'draft', 'model'), saved
    assert built['cost']['modelCalls'] == station['cost']['modelCalls'] + 2, built['cost']
    assert built['preview']['verdict'] == station['preview']['verdict'], built['preview']['verdict']
    for session in (owner, stage):
        assert not any(p['id'] == 'gift_station' for p in call('/api/apps', session=session)['packages'])
    develop(run, 409)
    passed('the run builds once under its own lease: a pause keeps the build, resuming finishes without another call, nothing is staged')

    # 3. A build that was saved before the worker could note it is found again and not paid for twice.
    sql(f"UPDATE tasks SET run_state='uncertain',run_checkpoint=run_checkpoint-'development',run_applied=false WHERE tenant='{shop}' AND id='{run}'"
        if sql("SELECT count(*) FROM information_schema.columns WHERE table_name='tasks' AND column_name='run_applied'") == '1' else
        f"UPDATE tasks SET run_state='uncertain',run_checkpoint=run_checkpoint-'development' WHERE tenant='{shop}' AND id='{run}'")
    control(run, 'resume')
    again = ended(owner, run)
    assert again['state'] == 'ready' and again['development']['buildId'] == result['buildId'], again
    assert calls() == 1 and len(builds()) == 1, (calls(), builds())
    passed('an interrupted attempt that already saved its version is taken over by its approval, brief and workspace')

    # 4. A killed worker leaves the build uncertain; nobody repeats the paid call on their own.
    second = tools['ask'](owner, need)['taskId']
    held(second)
    lease = sql(f"SELECT id FROM resource_leases WHERE tenant='{shop}' ORDER BY expires_at DESC LIMIT 1")
    worker.kill()
    worker.wait(timeout=10)
    if lease:
        sql(f"UPDATE resource_leases SET expires_at=now()-interval '1 second' WHERE id='{lease}'")
    sql(f"UPDATE tasks SET run_until=now()-interval '1 second' WHERE tenant='{shop}' AND id='{second}'")
    worker = tools['start']('agent-worker')
    uncertain = ended(owner, second, 'uncertain', 'ready', 'failed')
    assert uncertain['state'] == 'uncertain' and uncertain['error']['code'] == 'agent_development_interrupted', uncertain
    time.sleep(1)
    assert calls() == 2, state['calls']
    state['hold'].set()
    assert control(second, 'cancel')['state'] == 'cancelled'
    passed('a build whose worker died is uncertain; no other worker repeats its paid call')

    # 5. The shop stop ends a build in progress.
    third = tools['ask'](owner, need)['taskId']
    held(third)
    current = call('/api/agent/control', session=owner)
    stopped = call('/api/agent/control', {'stopped': True, 'revision': current['revision'], 'approve': True}, owner)
    assert run_of(owner, third)['state'] == 'cancelled'
    value = until(lambda: (v := run_of(owner, third))['development']['failedAttempts'] and v, 'the stopped attempt is noted', 20)
    state['hold'].set()
    time.sleep(1)
    assert value['state'] == 'cancelled' and 'outcome' not in value['development'], value
    assert len(builds()) == 1, 'A stopped run still saved a version'
    call('/api/agent/control', {'stopped': False, 'revision': stopped['revision'], 'approve': True}, owner)
    call(f'/api/agent/runs/{third}/resume', {'revision': value['revision'], 'approve': True}, owner, 409)
    passed('stopping the agents of the shop drops a build in progress; its attempt stays with the cancelled run')

    # 6. The daily AI limit counts each model call of the build.
    fourth = tools['ask'](owner, need)['taskId']
    known = calls()
    sql(f"INSERT INTO tenant_resource_limits(tenant,daily_ai) VALUES('{shop}',{attempts()}) ON CONFLICT(tenant) DO UPDATE SET daily_ai=EXCLUDED.daily_ai")
    develop(fourth)
    limited = ended(owner, fourth)
    assert limited['state'] == 'failed' and limited['error']['status'] == 429, limited
    assert limited['development']['failedAttempts'] == 1 and calls() == known, (limited, state['calls'])
    assert sql(f"SELECT count(*) FROM failed_builds WHERE tenant='{shop}'") == '0', 'An attempt without a model answer is no failed build'
    sql(f"DELETE FROM tenant_resource_limits WHERE tenant='{shop}'")
    control(fourth, 'resume')
    done = ended(owner, fourth)
    assert done['state'] == 'ready' and done['development']['outcome'] == 'build' and calls() == known + 1, done
    passed('an exhausted daily AI limit fails the build before any call; after it is raised the same run builds')

    # 7. App Studio may still find that the work exists or cannot be done; the run ends with that answer and no version.
    usual, known, saved = state['triage'], calls(), len(builds())
    answers = (({'answer': 'not_possible', 'entry': '', 'reason': 'No extension can call the label printer.'},
                {'outcome': 'notPossible', 'reason': 'No extension can call the label printer.'}),
               ({'answer': 'exists', 'entry': 'automation.save', 'reason': ''}, {'outcome': 'exists', 'entry': 'automation.save'}))
    for told, expected in answers:
        run = tools['ask'](owner, need)['taskId']
        state['triage'] = {**usual, 'kind': 'none', **told}
        try:
            develop(run)
            value = ended(owner, run)
        finally:
            state['triage'] = usual
        # Nothing was applied, so the run never counts as applied work; it cannot be approved a second time either.
        assert value['state'] == 'ready' and value['approvalRequired'] and value['error'] is None, value
        assert {k: value['development'].get(k) for k in expected} == expected and 'buildId' not in value['development'], value
        develop(run, 409)
    assert calls() == known and len(builds()) == saved, (state['calls'], builds())
    passed('a brief App Studio cannot build, or that an entry already does, ends its run with that answer and stores nothing')
    return built
