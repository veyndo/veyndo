"""Taking back one of two released versions of the same extension: the shop returns to the one before it, with its records and its price rules."""
import copy

from testing.app_price_rules import package
from testing.need_development import extension


def verify_versions(tools):
    call, sql, ended, run_of, ask, state = (tools[k] for k in ('call', 'sql', 'ended', 'run_of', 'ask', 'state'))
    owner, _ = tools['account']('versions')
    shop = owner['x-tenant']
    workspace = call('/api/environments', {'name': 'Versions'}, owner)['id']
    previous = state['extension']

    def version(app, number, change=None):
        """One need for the same extension, built by its run; once it is released, a need no longer builds it."""
        need = f'Our counter needs {app} number {number}'
        state['recorded'][need] = [(lambda seen: True, tools['answer']('A checklist.', tools['verdict'](
            'build', 'Orders carry no checklist.', ['orders'], work={'app': app, 'brief': f'Checklist number {number}.'})))]
        run = ask(owner, need)
        # The approval of changes has nothing to write for a build and leaves the approval of the development open.
        call(f"/api/agent/tasks/{run['taskId']}/apply", {'approve': True}, owner, 409)
        state['extension'] = extension()
        if change:
            change(state['extension']['manifest']['entities'])
        call(f"/api/agent/runs/{run['taskId']}/develop", {'revision': run['revision'], 'approve': True, 'environment': workspace}, owner)
        built = ended(owner, run['taskId'])
        assert built['state'] == 'ready' and built['development']['outcome'] == 'build', built
        return run['taskId'], built['development']

    def release(built):
        run, build = built
        app = build['app']
        tools['release_ready'](owner, {'id': build['buildId'], 'digest': build['digest']})
        call(f"/api/developer/builds/{build['buildId']}/stage", {'approve': True, 'digest': build['digest']}, owner)
        found = next(c for c in call(f'/api/environments/{workspace}/diff', session=owner)['changes'] if c['key'] == 'app:' + app)
        call(f'/api/environments/{workspace}/release', {'approve': True, 'selections': [{'key': found['key'], 'digest': found['digest']}]}, owner)
        assert live(app) == (build['version'], True), live(app)
        return run, build['version']

    def live(app):
        package = next(p for p in call('/api/apps', session=owner)['packages'] if p['id'] == app)
        return package['version'], package['active']

    def take_back(run, expected=200):
        return call('/api/intelligence/autonomy.revert', {'approve': True, 'taskId': run}, owner, expected, 'POST')

    def price_rules(app):
        listed = call('/api/merchant/commerce/eis/evaluators', session=owner)['evaluators']
        return {e['version']: e['status'] for e in listed if e['portId'] == f'app.{app}.tenth_free'}

    def field(name, *labels):
        return {'name': name, 'kind': 'string', 'label': dict(zip(('en', 'de', 'fr', 'es'), labels, strict=True))}

    ribbon = field('ribbon', 'Ribbon', 'Schleife', 'Ruban', 'Cinta')

    def color(entities):
        entities[0]['fields'].append(field('color', 'Color', 'Farbe', 'Couleur', 'Color'))

    def photo(entities):
        entities.append({**copy.deepcopy(entities[0]), 'name': 'photo'})

    try:
        desk = [version('gift_desk', 1), version('gift_desk', 2, color)]
        photos = [version('gift_photos', 1), version('gift_photos', 2, photo)]
        first, one = release(desk[0])
        second, two = release(desk[1])
        # The result and its note belong together: without the note nothing is taken back.
        sql("CREATE FUNCTION refuse_note() RETURNS trigger LANGUAGE plpgsql AS $$BEGIN IF NEW.run_checkpoint ? 'development-reverted' THEN "
            "RAISE EXCEPTION 'no note'; END IF; RETURN NEW; END$$; "
            'CREATE TRIGGER refuse_note BEFORE UPDATE ON tasks FOR EACH ROW EXECUTE FUNCTION refuse_note()')
        take_back(second, 500)
        sql('DROP TRIGGER refuse_note ON tasks; DROP FUNCTION refuse_note()')
        assert live('gift_desk') == (two, True) and 'revertedAt' not in run_of(owner, second)['development'], live('gift_desk')
        back = take_back(second)
        assert back['reverted'] == ['app.gift_desk'] and back['restoredVersion'] == one, back
        assert live('gift_desk') == (one, True) and run_of(owner, second)['development']['revertedAt'], live('gift_desk')
        fields = sql(f"SELECT jsonb_path_query_array(definition,'$.fields[*].name') FROM app_models WHERE tenant='{shop}' AND app='gift_desk'")
        assert 'title' in fields and 'color' not in fields, fields
        assert take_back(second)['skipped'][0]['reason'] == 'changed_since' and live('gift_desk') == (one, True)
        # Before the first version none ran.
        assert 'restoredVersion' not in take_back(first) and live('gift_desk') == (one, False), live('gift_desk')

        # Records only the current version knows keep it in place.
        release(photos[0])
        latest, number = release(photos[1])
        assert take_back(latest)['skipped'] == [{'app': 'gift_photos', 'reason': 'records_need_it'}], take_back(latest)
        assert live('gift_photos') == (number, True), live('gift_photos')

        # A price rule comes and goes with the version that brings it, also when the shop returns to that version. Both
        # versions keep the same list, with a field of its own: the very list of another app is refused as a duplicate.
        kept = next(p for p in call('/api/apps', session=owner)['packages'] if p['id'] == 'gift_desk')['manifest']
        rules = package('tenth_prices')
        priced = {**copy.deepcopy(kept), **{k: rules[k] for k in ('id', 'version', 'name', 'priceRules')}, 'permissions': sorted({*kept['permissions'], *rules['permissions']})}
        priced['entities'][0]['fields'].append(ribbon)
        written = call('/api/developer/import', {'environment': workspace, 'prompt': 'Every tenth piece is free', 'summary': priced['name'], 'manifest': priced}, owner)
        listed = version('tenth_prices', 2, lambda entities: (entities[0]['fields'].append(ribbon), color(entities)))
        assert price_rules('tenth_prices') == {}, price_rules('tenth_prices')
        release((None, {'app': 'tenth_prices', 'buildId': written['id'], 'digest': written['digest'], 'version': priced['version']}))
        assert price_rules('tenth_prices') == {'1.0.0': 'active'}, price_rules('tenth_prices')
        listing, _ = release(listed)
        assert price_rules('tenth_prices') == {'1.0.0': 'retired'}, price_rules('tenth_prices')
        assert take_back(listing)['restoredVersion'] == priced['version'], live('tenth_prices')
        assert price_rules('tenth_prices') == {'1.0.0': 'active'}, price_rules('tenth_prices')
    finally:
        state['extension'] = previous
    tools['passed']('taking back the second of two versions returns to the first with its records, or keeps it when they need it; result and note are saved together; a price rule ends and returns with the version that brings it')
