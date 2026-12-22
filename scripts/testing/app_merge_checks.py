"""App Studio iterations against the real server: a person's labels, texts, layout, views and block positions survive an edit run and a compose run, conflicts wait for a choice, and every provider call counts against the daily quota."""
import copy


def names(text):
    return {'en': text, 'de': text + ' (de)', 'fr': text + ' (fr)', 'es': text + ' (es)'}


def block(manifest, view, name):
    return next(b for v in manifest['views'] if v['id'] == view for b in v['blocks'] if b['id'] == name)


def patch(state, *edits):
    """The next provider answer is an RFC 6902 edit."""
    state.update(edits=list(edits), compose=False)


def compose(state, manifest, version):
    """The next provider answer is a whole definition."""
    state.update(compose=True, repair=False, composed={**copy.deepcopy(manifest), 'version': version})


def iterations(call, state, seen, stage, pattern, unique, foreign):
    """Pattern, first proposal, a person's work, an edit run, a choice, a compose run and an edit while the proposal waits."""
    start = copy.deepcopy(pattern)
    start.update(id='iterated_' + unique, version='0.1.0')
    start['views'][0]['layout'] = 'form'
    start['views'][0]['blocks'][0]['geometry'] = {'x': 0, 'y': 0, 'w': 6, 'h': 6}
    start['views'][0]['blocks'].append(
        {'id': 'intro', 'kind': 'text', 'title': names('Before you start'), 'text': names('Read this first'),
         'geometry': {'x': 6, 'y': 0, 'w': 6, 'h': 4}})
    state['manifest'] = start
    model = {'provider': 'ollama', 'model': 'synthetic-model'}

    def generate(manifest, prompt, mode='edit', expected=200, **origin):
        body = {'environment': stage, 'prompt': prompt, 'manifest': manifest, 'inference': model, 'mode': mode, **origin}
        return call('/api/developer/generate', body, expected)

    def pointers(build):
        return sorted(c['pointer'] for c in build['conflicts'])

    hint = {'id': 'hint', 'kind': 'text', 'title': names('Hint'), 'text': names('Written by the model'),
            'geometry': {'x': 6, 'y': 4, 'w': 6, 'h': 4}}
    patch(state, ('/views/0/blocks/-', hint), ('/name', names('Care app')))
    first = generate(start, 'Add a hint', start=start)
    # Nobody had touched the pattern, so the proposal arrives as answered.
    assert first['conflicts'] == [] and first['origin'] == 'model' and first['parent'] is None
    assert block(first['manifest'], 'workspace', 'hint')['text'] == names('Written by the model')
    assert 'edited these members by hand' not in str(seen[-1])

    # A person renames, rewrites, moves, changes the layout of a field label and adds a view with its surface.
    human = copy.deepcopy(first['manifest'])
    human['version'] = '0.2.0'
    block(human, 'workspace', 'editor')['title']['de'] = 'Von Hand benannt'
    block(human, 'workspace', 'intro')['text'] = names('Written by a person')
    block(human, 'workspace', 'intro')['geometry'] = {'x': 0, 'y': 8, 'w': 12, 'h': 4}
    human['entities'][0]['fields'][1]['label']['en'] = 'Headline'
    human['views'].append({'id': 'by_hand', 'layout': 'grid', 'blocks': [
        {'id': 'note', 'kind': 'text', 'title': names('My view'), 'text': names('My text')}]})
    human['surfaces'].append({**copy.deepcopy(human['surfaces'][0]), 'id': 'by_hand', 'uiPath': 'native/by_hand',
                              'label': names('My surface')})
    saved = call('/api/developer/import', {'environment': stage, 'prompt': 'Saved from the editor', 'origin': 'person',
                                           'manifest': human, 'summary': human['name'], 'parent': first['digest']})
    assert saved['origin'] == 'person' and saved['parent'] == first['digest'] and 'conflicts' not in saved
    mine = saved['manifest']

    def kept(manifest):
        """Every part the person changed, wherever the model has put its own."""
        assert block(manifest, 'workspace', 'editor')['title']['de'] == 'Von Hand benannt'
        assert block(manifest, 'workspace', 'intro')['text'] == names('Written by a person')
        assert block(manifest, 'workspace', 'intro')['geometry'] == {'x': 0, 'y': 8, 'w': 12, 'h': 4}
        assert manifest['entities'][0]['fields'][1]['label']['en'] == 'Headline'
        assert next(v for v in manifest['views'] if v['id'] == 'by_hand') == mine['views'][-1]
        assert next(s for s in manifest['surfaces'] if s['id'] == 'by_hand')['label'] == names('My surface')

    # Edit run: the model replaces the whole view list from its own earlier version and adds one block.
    views = copy.deepcopy(first['manifest']['views'])
    views[0]['blocks'][0]['title'] = names('Model title')
    views[0]['blocks'][2]['text'] = names('Rewritten by the model')
    views[0]['blocks'].append({**hint, 'id': 'second_hint', 'geometry': {'x': 6, 'y': 12, 'w': 6, 'h': 4}})
    patch(state, ('/views', views), ('/name', names('Renamed app')))
    edit = generate(mine, 'Improve the page', parent=saved['digest'])
    kept(edit['manifest'])
    assert edit['parent'] == saved['digest'] and edit['manifest']['name'] == names('Renamed app')
    title = block(edit['manifest'], 'workspace', 'editor')['title']
    assert title == {**names('Model title'), 'de': 'Von Hand benannt'}
    assert block(edit['manifest'], 'workspace', 'hint')['text'] == names('Rewritten by the model')
    assert block(edit['manifest'], 'workspace', 'second_hint')['kind'] == 'text'
    assert pointers(edit) == ['/views/by_hand', '/views/workspace/blocks/editor/title/de',
                              '/views/workspace/blocks/intro/geometry', *(
                                  f'/views/workspace/blocks/intro/text/{locale}' for locale in ('de', 'en', 'es', 'fr'))]
    german = next(c for c in edit['conflicts'] if c['pointer'].endswith('/title/de'))
    assert german == {'pointer': german['pointer'], 'kind': 'changed', 'human': 'Von Hand benannt',
                      'ai': 'Model title (de)', 'accepted': False}
    assert next(c for c in edit['conflicts'] if c['pointer'] == '/views/by_hand')['kind'] == 'removed'
    # The model is told which members a person wrote.
    assert '/views/workspace/blocks/intro/geometry' in str(seen[-1]) and '/surfaces/by_hand' in str(seen[-1])
    print('PASS an edit run that replaces the whole view list keeps the label, text, position, field name, view and surface a person changed; each difference is a named conflict')

    # The reviewer gives one place to the model; the result is a new immutable version of the same proposal.
    merge = '/api/developer/builds/' + edit['id'] + '/merge'
    choice = call(merge, {'environment': stage, 'manifest': mine, 'accept': [german['pointer']]})
    assert block(choice['manifest'], 'workspace', 'editor')['title'] == names('Model title')
    assert block(choice['manifest'], 'workspace', 'intro')['text'] == names('Written by a person')
    assert [c['pointer'] for c in choice['conflicts'] if c['accepted']] == [german['pointer']]
    assert choice['parent'] == edit['digest'] and choice['version'] not in (edit['version'], mine['version'])
    assert choice['summary'] == edit['summary']

    # Compose run: the model answers with its own first version only, without anything the person made.
    accepted = choice['manifest']
    block(human := copy.deepcopy(accepted), 'workspace', 'editor')['title']['de'] = 'Wieder von Hand'
    compose(state, first['manifest'], '0.9.0')
    whole = generate(human, 'Start over with a simpler page', mode='compose', parent=choice['digest'])
    mine = {**mine, 'views': human['views']}
    assert block(whole['manifest'], 'workspace', 'editor')['title']['de'] == 'Wieder von Hand'
    assert block(whole['manifest'], 'workspace', 'editor')['title']['en'] == start['views'][0]['blocks'][0]['title']['en']
    assert block(whole['manifest'], 'workspace', 'intro')['text'] == names('Written by a person')
    assert block(whole['manifest'], 'workspace', 'intro')['geometry'] == {'x': 0, 'y': 8, 'w': 12, 'h': 4}
    assert whole['manifest']['entities'][0]['fields'][1]['label']['en'] == 'Headline'
    assert {'by_hand'} <= {v['id'] for v in whole['manifest']['views']} & {s['id'] for s in whole['manifest']['surfaces']}
    # Actions the host derives from the data models never ask the reviewer anything.
    assert not any(p.startswith('/actions') for p in pointers(whole)), pointers(whole)
    # What only the model had written is the model's to take back, also three versions later.
    assert all(b['id'] != 'second_hint' for v in whole['manifest']['views'] for b in v['blocks'])
    assert block(whole['manifest'], 'workspace', 'hint')['text'] == names('Written by the model')
    stored = next(b for b in call('/api/developer')['builds'] if b['id'] == whole['id'])
    assert stored['manifest'] == whole['manifest'] and stored['origin'] == 'model' and stored['parent'] == choice['digest']
    print('PASS a compose run from the first version keeps the work of a person across three proposals and takes back only what the model had written; the reviewer can give single conflicts to the model')

    # The canvas moved on while the proposal was open: merging again keeps both.
    now = copy.deepcopy(human)
    block(now, 'workspace', 'hint')['text']['en'] = 'Typed while the model worked'
    now['name']['fr'] = 'Nom choisi'
    before = len(seen)
    again = call('/api/developer/builds/' + whole['id'] + '/merge', {'environment': stage, 'manifest': now})
    assert len(seen) == before, 'A renewed merge asked the model again'
    assert block(again['manifest'], 'workspace', 'hint')['text'] == {**names('Written by the model'), 'en': 'Typed while the model worked'}
    assert again['manifest']['name'] == {**names('Care app'), 'fr': 'Nom choisi'}
    assert '/views/workspace/blocks/hint/text/en' in pointers(again) and '/name/fr' in pointers(again)
    assert not any(b['id'] == 'second_hint' for v in again['manifest']['views'] for b in v['blocks'])
    count = len(call('/api/developer')['builds'])
    other = {**now, 'id': 'other_' + unique}
    call(merge, {'environment': stage, 'manifest': other}, 409)
    call(merge, {'environment': stage, 'manifest': {**now, 'entities': 'none'}}, 400)
    call('/api/developer/builds/' + saved['id'] + '/merge', {'environment': stage, 'manifest': now}, 409)
    call('/api/developer/builds/absent/merge', {'environment': stage, 'manifest': now}, 404)
    for scope, status in foreign:
        call(merge, {'environment': stage, 'manifest': now}, status, scope)
    generate(now, 'Unknown origin', expected=409, parent='0' * 64)
    assert len(call('/api/developer')['builds']) == count
    print('PASS a proposal the canvas has overtaken merges again without a model call; foreign shops, other apps, plain versions and unknown origins are refused without a new version')

    task = call('/api/developer/task', {'environment': stage, 'prompt': 'Agent revision', 'agent': 'codex', 'manifest': now, 'parent': again['digest']})
    assert task['parent'] == again['digest'] and 'iteration' in task['extensionContract']
    # A coding agent names the version it worked on; the same rule protects the person.
    agent = {**copy.deepcopy(first['manifest']), 'version': '1.0.0'}
    rpc = call('/mcp', {'jsonrpc': '2.0', 'id': 7, 'method': 'tools/call', 'params': {'name': 'developer.import', 'arguments': {
        'environment': stage, 'prompt': 'Agent revision', 'manifest': agent, 'summary': agent['name'], 'parent': again['digest']}}})
    assert not rpc['result'].get('isError'), rpc
    imported = rpc['result']['structuredContent']
    assert imported['origin'] == 'agent' and block(imported['manifest'], 'workspace', 'hint')['text']['en'] == 'Typed while the model worked'
    assert any(v['id'] == 'by_hand' for v in imported['manifest']['views']) and imported['conflicts']
    # Without a named origin an import stays exactly what the agent sent.
    exact = call('/api/developer/import', {'environment': stage, 'prompt': 'Complete replacement', 'manifest': {**agent, 'version': '1.0.1'}, 'summary': agent['name']})
    assert [v['id'] for v in exact['manifest']['views']] == ['workspace'] and 'conflicts' not in exact
    print('PASS a coding agent that names its starting version is merged by the same rule over MCP; an import without one is stored as sent')


def quota(call, sql, state, seen, stage, manifest, tenant):
    """The daily AI quota of the shop counts each provider call of the Studio, the repair included."""
    used = lambda: int(sql(f"SELECT coalesce(sum(attempts),0) FROM tenant_ai_usage WHERE tenant='{tenant}'"))
    asked = len(seen) + len(state['triages'])
    assert used() == asked, (used(), asked)
    limit = lambda n: sql(f"INSERT INTO tenant_resource_limits(tenant,daily_ai,revision) VALUES('{tenant}',{n},1) ON CONFLICT(tenant) DO UPDATE SET daily_ai=excluded.daily_ai")
    request = {'environment': stage, 'prompt': 'One more change', 'manifest': manifest,
               'inference': {'provider': 'ollama', 'model': 'synthetic-model'}, 'mode': 'edit'}
    builds = lambda: len(call('/api/developer')['builds'])
    before, calls = builds(), len(seen)
    # One call is left: an answer that needs a repair stops at the quota instead of asking a second time.
    limit(used() + 1)
    patch(state, ('/entities/0/fields', []))
    refused = call('/api/developer/generate', request, 429)
    assert refused['errors'][0]['detail'] == 'Daily AI request quota reached'
    assert len(seen) == calls + 1 and builds() == before
    call('/api/developer/generate', request, 429)
    assert len(seen) == calls + 1, 'A provider was called beyond the daily quota'
    # Invalid requests never use up the budget.
    limit(used() + 1)
    call('/api/developer/generate', {**request, 'prompt': ''}, 400)
    patch(state, ('/views/0/blocks/0/title', {'en': 'Within quota'}))
    call('/api/developer/generate', request)
    assert len(seen) == calls + 2 and builds() == before + 1
    call('/api/developer/generate', request, 429)
    sql(f"DELETE FROM tenant_resource_limits WHERE tenant='{tenant}'")
    print('PASS App Studio generation counts every provider call against the daily AI quota and stops before the next one')
