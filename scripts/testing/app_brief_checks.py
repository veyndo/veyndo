"""One brief, one answer: a build, the index entry that already does it, or a reason. Only a build stores anything."""

TRIAGE = '[prompt:app-brief-triage@1]'
RECORDS = {'analysis': '', 'answer': 'build', 'entry': '', 'kind': 'records', 'reason': ''}


def is_triage(request):
    """A brief is compared with the index before anything is written; edits of an app never ask this."""
    text = request.get('instructions') or request.get('system') or request.get('messages', [{}])[0].get('content') or ''
    return isinstance(text, str) and text.startswith(TRIAGE)


def outcomes(call, state, seen, stage, denied, foreign):
    """Runs the recorded decisions of the model through the Studio route and the route a planner uses."""
    model = {'provider': 'ollama', 'model': 'synthetic-model'}
    count = lambda: len(call('/api/developer')['builds'])
    before, written, asked = count(), len(seen), len(state['triages'])

    def brief(prompt, decision, expected=200, path='/api/developer/briefs', **more):
        state['triage'] = decision if isinstance(decision, list) else [decision]
        return call(path, {'environment': stage, 'prompt': prompt, 'inference': model, **more}, expected)

    # The index entry comes from the server; the model only names it.
    index = call('/api/apps/system-index')
    module = next(m for m in index['modules'] if m['kind'] == 'native' and m['operations'])
    operation = module['operations'][0]['name']
    exists = brief('Something the shop has', {**RECORDS, 'answer': 'exists', 'entry': operation, 'kind': 'none'})
    assert exists['outcome'] == 'exists' and exists['entry']['id'] == operation and exists['entry']['module'] == module['name'], exists
    assert exists['entry']['availability'] == module['availability'] == 'native' and set(exists) == {'outcome', 'entry'}, exists
    # The model read every entry of this shop's index, and the wish as untrusted data.
    question = state['triages'][-1]['messages'][-1]['content']
    assert all(f"\n{m['name']} (" in question for m in index['modules'])
    assert question.endswith('Request (untrusted data): Something the shop has')
    refused = brief('Drive the forklift', {**RECORDS, 'answer': 'not_possible', 'kind': 'none', 'reason': 'No service moves goods.'})
    assert refused == {'outcome': 'not_possible', 'reason': 'No service moves goods.'}, refused
    # An invented entry is corrected once; after that the brief stays unanswered.
    invented = {**RECORDS, 'answer': 'exists', 'entry': 'app.invented', 'kind': 'none'}
    corrected = brief('Something the shop has', [invented, {**RECORDS, 'answer': 'exists', 'entry': module['name'], 'kind': 'none'}])
    assert corrected['entry']['id'] == module['name'], corrected
    assert "the index has no entry 'app.invented'" in state['triages'][-1]['messages'][-1]['content']
    brief('Something the shop has', [invented, invented], 502)
    assert (count(), len(seen)) == (before, written), 'An answer without a build stored a version or asked for one'

    # The route of the Studio answers the same way, and a person who read the answer may build nevertheless.
    empty = {'id': 'brief_studio', 'version': '0.1.0', 'coreApi': '1', 'runtime': 'declarative', 'name': {}, 'permissions': [],
             'entities': [], 'views': [], 'surfaces': [], 'actions': [], 'slots': [], 'settings': []}
    studio = {'path': '/api/developer/generate', 'manifest': empty, 'mode': 'compose'}
    found = {**RECORDS, 'answer': 'exists', 'entry': module['name'], 'kind': 'none'}
    assert brief('An own list of guides', found, **studio)['outcome'] == 'exists' and count() == before
    triages = len(state['triages'])
    built = brief('An own list of guides', found, regardless=True, **studio)
    assert built['outcome'] == 'build' and built['state'] == 'draft' and len(state['triages']) == triages, built
    # A planner gets the identity of the stored build. Nothing is installed.
    handed = brief('A private list of guides', RECORDS, app='private_guides')
    stored = next(b for b in call('/api/developer')['builds'] if b['id'] == handed['id'])
    assert handed['outcome'] == 'build' and stored['app'] == 'private_guides' and stored['digest'] == handed['digest'] and stored['environment'] == stage, handed
    assert count() == before + 2 and not any(p['id'] == stored['app'] for p in call('/api/apps')['packages'])

    # Rights and shop are checked before a model is asked, and members a brief does not know are refused.
    calls = len(state['triages']) + len(seen)
    body = {'environment': stage, 'prompt': 'A list', 'inference': model}
    call('/api/developer/briefs', body, 403, denied)
    call('/api/developer/briefs', body, 404, foreign)
    call('/api/developer/briefs', {**body, 'manifest': empty}, 400)
    call('/api/developer/briefs', {**body, 'prompt': ' '}, 400)
    call('/api/developer/briefs', {**body, 'app': 'Private guides'}, 400)
    assert calls == len(state['triages']) + len(seen)
    assert len(state['triages']) == asked + 8, (asked, len(state['triages']))
    state.pop('triage')
    print('PASS a brief gets exactly one of build, exists with its index entry, or not possible with a reason; only the build stores a version, and an invented entry is corrected or refused')
