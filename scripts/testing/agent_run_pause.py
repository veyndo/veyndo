"""Pause a real run between two model calls, restart its processes and continue it; withdrawn architecture knowledge stops the continuation."""
import json
import time
import uuid

from testing.app_approval import consent
from testing.runtime import ROOT, stop


def verify_pause(call, h, mode, sql, start, passed, started, release, captured, http, base, worker):
    tenant = h['x-tenant']

    def status(run):
        return call(base, '/api/agent/runs/' + run, h=h)

    def until(run, *states):
        for _ in range(200):
            value = status(run)
            if value['state'] in states:
                return value
            time.sleep(.1)
        raise AssertionError((states, value))

    def pause(run, expected=200, **changed):
        value = status(run)
        return call(base, f'/api/agent/runs/{run}/pause',
                    {'revision': value['revision'], 'approve': True, **changed}, h, expected)

    def resume(run):
        return call(base, f'/api/agent/runs/{run}/resume', {'revision': status(run)['revision'], 'approve': True}, h)

    def held(instruction):
        """A run whose first model call is on its way to the provider."""
        mode.update(block=False, blockRead=True)
        started.clear()
        release.clear()
        captured.clear()
        value = call(base, '/api/agent/chat', {'message': instruction, 'background': True,
                                               'inference': {'provider': 'openai'}}, h)
        assert started.wait(15), 'worker never reached its first model call'
        return value['run']['taskId'], value['conversationId']

    def paused_after_first_call(run):
        """The pause lets the call finish and saves it; the second call never starts."""
        asked = pause(run)
        assert asked['state'] == 'running' and asked['pauseRequested'], asked
        assert status(run)['pauseRequested'] and captured == ['read'], captured
        mode['blockRead'] = False
        release.set()
        value = until(run, 'paused', 'ready', 'failed', 'uncertain')
        assert value['state'] == 'paused' and value['completedModelSteps'] == 1, value
        assert not value['pauseRequested'] and value['error'] is None and value['preview'] is None, value
        return value

    def attempts():
        return sql(f"SELECT coalesce(sum(attempts),0) FROM tenant_ai_usage WHERE tenant='{tenant}'")

    # 1. Pause between two model calls, restart everything, continue.
    run, conversation = held('Prepare a bounded lamp proposal that waits for me')
    pause(run, 409, approve=False)
    pause(run, 409, revision=1)
    value = paused_after_first_call(run)
    row = json.loads(sql(f"SELECT json_build_object('lease',run_lease,'until',run_until,'pending',run_pending,'pause',run_pause) "
                         f"FROM tasks WHERE tenant='{tenant}' AND id='{run}'"))
    assert row == {'lease': None, 'until': None, 'pending': None, 'pause': False}, row
    call(base, '/api/agent/chat', {'conversationId': conversation, 'message': 'Another turn', 'background': True}, h, 409)
    pause(run, 409)
    worker.kill()
    worker.wait(timeout=10)
    stop(http)
    http, base = start('http')
    worker, _ = start('agent-worker')
    time.sleep(1)
    restored = call(base, f'/api/agent/conversations/{conversation}', h=h)['run']
    assert restored['state'] == 'paused' and restored['revision'] == value['revision'], restored
    assert captured == ['read'], captured
    before = attempts()
    resume(run)
    ready = until(run, 'ready', 'failed', 'uncertain')
    assert ready['state'] == 'ready' and ready['completedModelSteps'] == 2, ready
    assert captured == ['read', 'final'], captured
    first = ready['preview']
    assert attempts() == before, 'Continuing a paused run uses the attempt it was admitted with'
    progress = json.loads(sql(f"SELECT json_agg(data->>'state' ORDER BY id) FROM outbox WHERE tenant='{tenant}' "
                              f"AND kind='intelligence.run.changed' AND data->>'taskId'='{run}'"))
    assert progress == ['queued', 'running', 'paused', 'queued', 'running', 'ready'], progress
    passed('A run paused between two model calls survives a server and worker restart; it continues from its saved call without another attempt')

    # 2. A queued run stops at once and no worker claims it.
    worker.kill()
    worker.wait(timeout=10)
    captured.clear()
    queued = call(base, '/api/agent/runs', {'instruction': 'Wait in the queue', 'inference': {'provider': 'openai'}}, h)['taskId']
    answer = call(base, '/mcp', {'jsonrpc': '2.0', 'id': 1, 'method': 'tools/call', 'params': {
        'name': 'merchant.run.pause', 'arguments': {'id': queued, 'revision': 1, 'approve': True}}}, h)
    assert not answer['result'].get('isError'), answer
    assert status(queued)['state'] == 'paused'
    worker, _ = start('agent-worker')
    time.sleep(1.5)
    assert status(queued)['state'] == 'paused' and not captured, captured
    call(base, f'/api/agent/runs/{queued}/cancel', {'revision': status(queued)['revision'], 'approve': True}, h)
    pause(queued, 409)
    passed('A queued run pauses at once over MCP, is never claimed while paused and can still be cancelled')

    # 3. A requested pause outlives a killed worker; a call without a known outcome stays uncertain.
    run, _ = held('Prepare a proposal whose worker dies')
    pause(run)
    lease = sql(f"SELECT id FROM resource_leases WHERE tenant='{tenant}' AND class='model' ORDER BY expires_at DESC LIMIT 1")
    worker.kill()
    worker.wait(timeout=10)
    sql(f"UPDATE resource_leases SET expires_at=now()-interval '1 second' WHERE id='{lease}'")
    sql(f"UPDATE tasks SET run_until=now()-interval '1 second' WHERE tenant='{tenant}' AND id='{run}'")
    mode['blockRead'] = False
    release.set()
    worker, _ = start('agent-worker')
    assert until(run, 'paused', 'uncertain', 'ready')['state'] == 'uncertain'
    call(base, f'/api/agent/runs/{run}/cancel', {'revision': status(run)['revision'], 'approve': True}, h)
    passed('A pause request never turns an interrupted provider call into a safely paused one')

    # 4. Architecture knowledge is rechecked on continuation, and evidence names only the domains it used.
    memory, _ = start('memory-worker')
    app = 'pause_probe_' + uuid.uuid4().hex[:8]
    manifest = json.loads((ROOT / 'extensions/apps/ontology-care/manifest.json').read_text())
    manifest.update(id=app, views=[], surfaces=[], apiRoutes=[])
    call(base, '/api/apps', consent({'manifest': manifest}), h)
    source = f"FROM knowledge_documents WHERE tenant='{tenant}' AND origin_kind='app' AND origin_id='{app}'"
    for _ in range(200):
        if sql(f'SELECT count(*) {source} AND NOT archived') == '1':
            break
        time.sleep(.1)
    else:
        raise AssertionError('The installed app never became architecture knowledge')
    document = sql(f'SELECT id {source}')

    def disclosed(run):
        saved = json.loads(sql(f"SELECT run_checkpoint->'context' FROM tasks WHERE tenant='{tenant}' AND id='{run}'"))
        assert document in {s.get('documentId') for s in saved['architectureSources']['sources']}, saved['architectureSources']
        assert document not in {s.get('documentId') for s in saved['documentSources']}, saved['documentSources']

    # The model reads a domain itself that shares no word with the instruction.
    model = 'probemodel' + uuid.uuid4().hex[:8]
    call(base, '/api/merchant/commerce/models/compile', {'rootId': model, 'versionReq': '=1.0.0', 'definitions': [
        {'id': model, 'version': '1.0.0', 'parameters': {}, 'exports': ['main'],
         'entries': [{'kind': 'capability', 'entryId': 'main', 'capability': 'orders.fulfilment', 'version': '^1.0.0'}]}]}, h)
    for _ in range(200):
        chunks = json.loads(sql(f"SELECT coalesce(json_agg(d.id||':'||c.position),'[]') FROM knowledge_documents d JOIN knowledge_chunks c "
                                f"ON c.tenant=d.tenant AND c.document_id=d.id WHERE d.tenant='{tenant}' AND d.origin_kind='model' AND d.origin_id='{model}'"))
        if chunks:
            break
        time.sleep(.1)
    else:
        raise AssertionError('The compiled model never became business model knowledge')
    mode['domainRead'] = {'domain': 'business_model', 'query': model}
    kept, _ = held(f'Use {app} for a bounded proposal')
    disclosed(kept)
    paused_after_first_call(kept)
    resume(kept)
    ready = until(kept, 'ready', 'failed', 'uncertain')
    assert ready['state'] == 'ready', ready
    mode.pop('domainRead')
    preview = ready['preview']
    used = {d['domain']: {s['sourceId'] for s in d['sources']} for d in preview['knowledgeDomains']}
    given = {domain: {s['sourceId'] for s in sources if s.get('sourceId')} for domain, sources in {
        'enterprise': preview['documentSources'],
        'business_model': preview['businessModelSources']['sources'],
        'software_architecture': preview['architectureSources']['sources'],
        'experience': preview['experienceSources']['sources']}.items()}
    reads = [r for r in preview['toolTrace'] if r['tool'] == 'knowledge.domain.search']
    assert len(reads) == 1 and not given['business_model'], (reads, given)
    given['business_model'] = {s['sourceId'] for s in reads[0]['result']['sources']}
    assert given['business_model'] and given['business_model'] <= set(chunks), (given, chunks)
    assert used == {domain: ids for domain, ids in given.items() if ids}, (used, given)
    assert 'software_architecture' in used, used
    assert 'business_model' not in [d['domain'] for d in first['knowledgeDomains']], first['knowledgeDomains']
    # No embedding provider runs beside this suite, so the shop has no vectors; the evidence says so.
    assert preview['documentRetrieval'] == {'state': 'not_indexed'}, preview['documentRetrieval']
    assert not any('text' in s for s in preview['architectureSources']['sources']), preview['architectureSources']
    explained = call(base, f'/api/agent/runs/{kept}/explanation', h=h)['explanation']
    assert {s['scope'] for s in explained['sources'] if s['reference'].startswith(document)} == {'apps.read'}, explained
    passed('Saved evidence names exactly the knowledge domains whose passages reached the model, in the prompt or by its own read, and says that no meaning search took part')

    withdrawn, _ = held(f'Use {app} for a second bounded proposal')
    disclosed(withdrawn)
    paused_after_first_call(withdrawn)
    # Only the projection is withdrawn: the app, its rights and the system index stay as they were.
    sql(f"UPDATE knowledge_documents SET archived=true WHERE tenant='{tenant}' AND id='{document}'")
    resume(withdrawn)
    stopped = until(withdrawn, 'ready', 'failed', 'uncertain')
    assert stopped['state'] == 'failed' and stopped['error']['status'] == 409, stopped
    assert captured == ['read'], captured
    passed('Withdrawing only an architecture source between pause and continuation stops the run before any further model call')
    stop(memory)
    package = next(p for p in call(base, '/api/apps', h=h)['packages'] if p['id'] == app)
    call(base, '/api/apps/' + app, {'active': False, 'revision': package['revision']}, h, method='PUT')
    mode.pop('blockRead')
    return http, base, worker
