#!/usr/bin/env python3
"""The five separate reviews before an App Studio release: what each role finds in a real build, what the runner measures
in Chromium, a model as a reviewer, and every way a release has to stop without them.

Starts its own server, database and signed runner. Needs Docker with `node:24-bookworm-slim` and the browser driver."""
import copy
import json
import os
import subprocess
import sys
import time
import uuid
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from urllib.parse import urlsplit

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'scripts'))

from testing.app_approval import consent  # noqa: E402
from testing.app_price_rules import OVERFLOWING, example  # noqa: E402
from testing.app_price_rules import package as price_package  # noqa: E402
from testing.app_reviews import clean_pages, claimed, finish  # noqa: E402
from testing.app_studio_server import MODEL, Model, runner, studio  # noqa: E402
from testing.database import psql  # noqa: E402

ROLES = ['architecture', 'security', 'behaviour', 'interface', 'economics']
LOCALES = ['de-DE', 'en-GB', 'es-ES', 'fr-FR']
WIDTHS = [390, 820, 1440]
RETURNS = json.loads((ROOT / 'extensions/apps/returns-workspace/manifest.json').read_text())
PRICING = json.loads((ROOT / 'extensions/apps/snapshot-pricing/manifest.json').read_text())
FURNITURE = json.loads((ROOT / 'extensions/apps/furniture-configurator/manifest.json').read_text())
RECORDED = json.loads((ROOT / 'fixtures/app-hooks/recorded/bulk_euro.json').read_text())
OTHER_MODEL = 'recorded-reviewer'


class Desk:
    """One shop with its private stage, as its owner works with App Studio."""

    def __init__(self, api, name):
        self.api, self.shop = api, api.owner(name)
        self.headers, self.stage, self.tenant = self.shop['headers'], self.shop['stage'], self.shop['tenant']

    def call(self, path, body=None, expected=200, method=None):
        return self.api.call(path, body, self.headers, expected, method)

    def saved(self, manifest, **more):
        """A version a coding agent or person hands in."""
        return self.call('/api/developer/import', {'environment': self.stage, 'prompt': 'Reviewed work', 'summary': manifest['name'],
                                                   'manifest': manifest, **more})

    def reviews(self, build, role=None, judge=None, expected=200):
        body = {'digest': build['digest'], **({'role': role} if role else {}), **({'judge': judge} if judge else {})}
        return self.call(f"/api/developer/builds/{build['id']}/reviews", body, expected)

    def standing(self, build):
        """The latest review of every role once the runner has nothing left to measure."""
        for _ in range(240):
            found = self.call(f"/api/developer/builds/{build['id']}/reviews")['overview']
            if not any(r['state'] == 'running' for r in found['reviews']):
                return found, {r['role']: r for r in found['reviews']}
            time.sleep(0.5)
        raise AssertionError(('The interface was never measured', found))

    def release(self, build, expected=200):
        """Installs the version in the private stage and publishes only this app."""
        self.call(f"/api/developer/builds/{build['id']}/stage", {'approve': True, 'digest': build['digest']})
        change = next(c for c in self.call(f'/api/environments/{self.stage}/diff')['changes'] if c['key'] == 'app:' + build['app'])
        return self.call(f'/api/environments/{self.stage}/release',
                         {'approve': True, 'selections': [{'key': change['key'], 'digest': change['digest']}]}, expected)

    def live(self, app):
        return next((p for p in self.call('/api/apps')['packages'] if p['id'] == app), None)


def named(manifest, prefix, version='1.0.0'):
    """A copy under an own id; an app of the catalogue keeps its reserved one."""
    m = copy.deepcopy(manifest)
    m.update(id=f'{prefix}_{uuid.uuid4().hex[:8]}', version=version)
    m.pop('distribution', None)
    return m


def blocking(standpoint):
    return sorted({f['rule'] for f in standpoint['review']['findings'] if f['blocking']})


def said(refusal):
    return refusal['errors'][0]['detail']


def five(desk, other):
    """All five run on their own over one digest, store who judged with what, and only then the release goes through."""
    build = desk.saved(named(RETURNS, 'board'))
    refused = said(desk.release(build, 409))
    assert all(role in refused for role in ROLES) and desk.live(build['app']) is None, refused
    started = desk.reviews(build)
    assert started['unfinished'] == [] and {r['role']: r['state'] for r in started['overview']['reviews']}['interface'] == 'running', started
    found, by = desk.standing(build)
    assert [r['role'] for r in found['reviews']] == ROLES and found['releasable'] is True, found
    assert {role: by[role]['state'] for role in ROLES} == {**dict.fromkeys(ROLES, 'passed'), 'economics': 'notApplicable'}, by
    reviews = {role: by[role]['review'] for role in ROLES}
    assert {r['buildDigest'] for r in reviews.values()} == {build['digest']}
    assert len({r['instruction'] for r in reviews.values()}) == len({r['instructionSha256'] for r in reviews.values()}) == 5
    assert len({r['id'] for r in reviews.values()}) == 5 and all(r['reviewer'] != r['author'] == found['author'] for r in reviews.values())
    assert {role: r['judgedBy'] for role, r in reviews.items()} == {**dict.fromkeys(ROLES, 'rules'), 'interface': 'browser'}
    seen = reviews['interface']['evidence']
    pages = {(p['surface'], p['locale'], p['width']) for p in seen['pages']}
    assert pages == {('workspace', locale, width) for locale in LOCALES for width in WIDTHS} and len(seen['pages']) == 12, pages
    assert seen['chromium'].split('.')[0].isdigit() and seen['axe'].startswith('4.') and len({p['screenshotSha256'] for p in seen['pages']}) == 12
    assert all(p['language'] == p['locale'] and p['texts'] > 5 and p['controls'] > 5 for p in seen['pages'])
    assert reviews['behaviour']['evidence'], reviews['behaviour']
    # Nobody else reads or runs them, and a member who may only read starts none.
    path = f"/api/developer/builds/{build['id']}/reviews"
    other.call(path, expected=404)
    other.reviews(build, expected=404)
    desk.release(build)
    assert desk.live(build['app'])['version'] == build['version']
    print('PASS five reviews run on their own over one digest: four by fixed rules, the interface in Chromium with axe and the keyboard in four languages and three sizes; before them the release names all five, after them it goes through')
    return build


def findings(desk, reviewed):
    """Every role finds its own kind of fault in a real build; the other roles still let it through, the release does not."""
    def spoiled(change, source=RETURNS, prefix='flawed'):
        m = named(source, prefix)
        change(m)
        return m

    def without_shipping_example(m):
        m['capability']['examples'] = [e for e in m['capability']['examples'] if e['hook'] != 'shipping']

    def stacked_buttons(m):
        # Two buttons on the same cells: one covers the other in every size with a grid.
        blocks = m['views'][0]['blocks']
        button = next(b for b in blocks if b['kind'] == 'button')
        m['views'][0]['layout'] = 'form'
        for block in blocks:
            block['geometry'] = {'x': 0, 'y': 0, 'w': 12, 'h': 2} if block is button else {'x': 0, 'y': 20 * blocks.index(block) + 2, 'w': 12, 'h': 12}
        second = copy.deepcopy(button)
        second['id'] = 'second'
        blocks.append(second)

    def foreign_text(m):
        m['views'][0]['blocks'].append({'id': 'note', 'kind': 'text', 'title': {'en': 'Note', 'de': 'Notiz'}, 'text': {'en': 'See https://collector.example.test/in'}})

    limited = price_package('limited_' + uuid.uuid4().hex[:8])
    limited['priceRules'][0].update(source=OVERFLOWING, examples=[example('ten', 10, 4500)])
    twin = copy.deepcopy(reviewed['manifest'])
    twin['id'] = 'twin_' + uuid.uuid4().hex[:8]
    cases = {
        'architecture': (twin, 'duplicate_capability'),
        'security': (spoiled(foreign_text), 'foreign_address'),
        'behaviour': (spoiled(without_shipping_example, PRICING, 'rules'), 'hook_without_example'),
        'interface': (spoiled(stacked_buttons), 'view_overlap'),
        'economics': (limited, 'decision_refused'),
    }
    # The first app would share its contracts with every variant of it, so it leaves before the others are judged.
    held = {}
    for role, (manifest, rule) in cases.items():
        if role == 'security':
            app = desk.live(reviewed['app'])
            desk.call(f"/api/apps/{app['id']}", {'active': False, 'revision': app['revision']}, method='PUT')
        build = desk.saved(manifest)
        desk.reviews(build)
        found, by = desk.standing(build)
        assert by[role]['state'] == 'failed' and rule in blocking(by[role]), (role, by[role])
        assert all(by[r]['state'] in ('passed', 'notApplicable') for r in ROLES if r != role), (role, by)
        refused = said(desk.release(build, 409))
        assert role in refused and not any(r in refused for r in ROLES if r != role) and found['releasable'] is False, refused
        assert desk.live(build['app']) is None
        held[role] = rule
    print('PASS each role stops a real build with its own finding while the four others pass:', ', '.join(f'{r} {x}' for r, x in held.items()))


def missing(desk):
    """Four of five are not enough, whichever is missing, and a later version starts from nothing."""
    m = named(PRICING, 'tiers')
    for number, absent in enumerate(ROLES):
        m['version'] = f'1.0.{number}'
        build = desk.saved(m)
        assert all(r['state'] == 'missing' for r in desk.standing(build)[1].values()), 'A changed version starts without any review'
        for role in ROLES:
            if role != absent:
                desk.reviews(build, role)
        found, by = desk.standing(build)
        assert [r for r in ROLES if by[r]['state'] == 'missing'] == [absent] and found['releasable'] is False, by
        refused = said(desk.release(build, 409))
        assert absent in refused and desk.live(m['id']) is None, refused
    desk.reviews(build, absent)
    desk.release(build)
    assert desk.live(m['id'])['version'] == m['version']
    # The same definition with one other word is another digest, on every way into the live shop.
    m.update(version='1.1.0', name={**m['name'], 'en': 'Tiers and more'})
    changed = desk.saved(m)
    assert all(r['state'] == 'missing' for r in desk.standing(changed)[1].values())
    desk.release(changed, 409)
    refused = said(desk.call('/api/apps', consent({'manifest': m}), 409))
    assert all(role in refused for role in ROLES), refused
    m['version'] = '1.1.1'
    assert 'App Studio' in said(desk.call('/api/apps', consent({'manifest': m}), 409))
    assert desk.live(m['id'])['version'] == '1.0.4'
    # An answer for another version than the merchant sees is refused.
    desk.reviews({**changed, 'digest': '0' * 64}, expected=409)
    print('PASS each of the five alone keeps the release shut, a changed version has none of them, and installing it directly in the live shop asks for the same reviews')


def measured_by_others(api, other):
    """Without a runner the measurement stays open; a result has to be complete, signed and about this digest."""
    build = other.saved(named(RETURNS, 'waiting'))
    other.reviews(build)
    path = f"/api/developer/builds/{build['id']}/reviews"

    def interface():
        return next(r for r in other.call(path)['overview']['reviews'] if r['role'] == 'interface')

    assert interface()['state'] == 'running'
    assert 'interface' in said(other.release(build, 409))
    work = claimed(api.base, other.tenant)
    assert work['request']['digest'] == build['digest'] and sorted(work['locales']) == LOCALES and work['widths'] == WIDTHS, work
    whole = {'digest': build['digest'], 'chromium': 'recorded', 'axe': 'recorded', 'pages': clean_pages(['workspace'], work)}
    finish(api.base, work, whole, key='another-key', expected=401)
    finish(api.base, work, {**whole, 'digest': '0' * 64}, expected=409)
    finish(api.base, work, {**whole, 'pages': whole['pages'][1:]}, expected=400)
    finish(api.base, {**work, 'lease': 'somebody-else'}, whole, expected=409)
    assert interface()['state'] == 'running' and other.live(build['app']) is None
    finish(api.base, work, whole)
    found = interface()
    # The recorded runner is named as what it is.
    assert found['state'] == 'passed' and found['review']['reviewer'] == 'browser:recorded-fixture', found
    # The page of the review shows one build to the holder of its pass and nothing without it.
    api.call(work['data'].split('?')[0], headers={'x-tenant': other.tenant}, expected=403)
    api.call(work['data'], headers={'x-tenant': other.tenant})
    api.call(work['data'].replace(build['id'], uuid.uuid4().hex), headers={'x-tenant': other.tenant}, expected=403)
    print('PASS a measurement of another digest, with a missing language, a wrong key or a foreign lease is refused, and the review stays open until a whole one arrives')


def judges(desk, model):
    """A model may add its judgement. It is recorded as a model, sees the build and its own role only, and never the model that wrote the app."""
    model.says(*[answer['answer'] for answer in RECORDED['answers']])
    choice = {'provider': 'ollama', 'model': MODEL}
    draft = {'id': 'bulk_' + uuid.uuid4().hex[:8], 'version': '1.0.0', 'coreApi': '1', 'runtime': 'declarative', 'category': 'operations',
             'name': {'en': 'Bulk'}, 'permissions': [], 'entities': [], 'views': [], 'surfaces': [], 'actions': []}
    build = desk.call('/api/developer/generate', {'environment': desk.stage, 'prompt': RECORDED['brief'], 'manifest': draft, 'inference': choice, 'mode': 'compose'})
    assert build['outcome'] == 'build', build
    written = len(model.asked)
    refused = desk.reviews(build, 'architecture', {'provider': 'ollama', 'model': MODEL}, 409)
    assert 'wrote this app' in said(refused) and len(model.asked) == written, refused
    desk.reviews(build)
    model.says({'verdict': 'passed', 'findings': [{'subject': 'reasonCode', 'detail': 'Name the reason after the rule', 'blocking': False}]})
    desk.reviews(build, 'economics', {'provider': 'ollama', 'model': OTHER_MODEL})
    found, by = desk.standing(build)
    review = by['economics']['review']
    assert found['author'] == f'model:ollama/{MODEL}', found['author']
    assert (review['judgedBy'], review['reviewer']) == ('model', f'model:ollama/{OTHER_MODEL}') and by['economics']['state'] == 'passed', review
    assert review['evidence']['rules'] and review['evidence']['model']['verdict'] == 'passed'
    assert [f['rule'] for f in review['findings'] if f['subject'] == 'reasonCode'] == ['model_finding'], review['findings']
    asked = json.dumps(model.asked[-1], ensure_ascii=False)
    assert model.asked[-1]['model'] == OTHER_MODEL and 'app-review-economics@' in asked and build['app'] in asked
    others = [json.dumps(by[role]['review']['evidence'], ensure_ascii=False) for role in ROLES if role != 'economics']
    assert not any(f'app-review-{role}@' in asked for role in ROLES if role != 'economics')
    assert not any(key in asked for key in ('textsSearched', 'credentialPatterns', 'unusedPermissions')) and any('textsSearched' in o for o in others)
    assert found['releasable'] is True
    model.says({'verdict': 'failed', 'findings': [{'subject': 'discount', 'detail': 'The discount has no upper limit', 'blocking': True}]})
    desk.reviews(build, 'economics', {'provider': 'ollama', 'model': OTHER_MODEL})
    found, by = desk.standing(build)
    assert by['economics']['state'] == 'failed' and blocking(by['economics']) == ['model_finding'] and found['releasable'] is False
    assert 'economics' in said(desk.release(build, 409)) and desk.live(build['app']) is None
    # A verdict without a checkable reason stops the release as well, and an unreadable one is no review.
    model.says({'verdict': 'failed', 'findings': []})
    desk.reviews(build, 'economics', {'provider': 'ollama', 'model': OTHER_MODEL})
    assert blocking(desk.standing(build)[1]['economics']) == ['model_refused']
    # The fixed rules pass as before. That is no answer to the objection; another judgement by a model is.
    for again in ('economics', None):
        desk.reviews(build, again)
        found, by = desk.standing(build)
        assert by['economics']['state'] == 'failed' and by['economics']['review']['judgedBy'] == 'model' and found['releasable'] is False, by['economics']
    assert 'economics' in said(desk.release(build, 409)) and desk.live(build['app']) is None
    model.says({'verdict': 'passed', 'findings': []})
    desk.reviews(build, 'economics', {'provider': 'ollama', 'model': OTHER_MODEL})
    assert desk.standing(build)[0]['releasable'] is True
    print('PASS a second model judges with the instruction of one role and is stored as that model; its objection stops the release until a model judges again, and the model that wrote the app is refused before it is asked')


def configurator(desk):
    """A copy of the bundled configurator can go live; one whose price code has no example cannot."""
    m = named(FURNITURE, 'furniture')
    build = desk.saved(m)
    desk.reviews(build)
    found, by = desk.standing(build)
    bounded = [f for f in by['security']['review']['findings'] if f['rule'] == 'public_write']
    assert [(f['subject'], f['blocking']) for f in bounded] == [('configure', False)], bounded
    assert found['releasable'] is True, {role: blocking(by[role]) for role in ROLES}
    desk.release(build)
    assert desk.live(m['id'])['version'] == '1.0.0'
    silent = named(FURNITURE, 'silent')
    silent['configuration']['inputs'].pop('examples')
    build = desk.saved(silent)
    desk.reviews(build, 'behaviour')
    assert blocking(desk.standing(build)[1]['behaviour']) == ['configuration_without_example']
    assert 'behaviour' in said(desk.release(build, 409)) and desk.live(silent['id']) is None
    print('PASS a copy of the bundled product configurator passes all five and goes live; price code without an example does not')


def price_rules(desk, other, url):
    """A price rule changes in the transaction of its app, and it stays with its shop in a handover."""
    m = price_package('tenth_' + uuid.uuid4().hex[:8])
    rule = f"app.{m['id']}.tenth_free"
    desk.call('/api/apps', consent({'manifest': m}))
    name = url.rsplit('/', 1)[1].split('?')[0]
    command = psql(os.environ['TEST_DB_CONTAINER'], urlsplit(url).username, name, '-v', 'ON_ERROR_STOP=1', '-qtA')

    def stands():
        state = subprocess.run(command, input=f"SELECT (SELECT active FROM app_packages WHERE id='{m['id']}'), (SELECT status FROM kernel_evaluator_registry WHERE port_id='{rule}');",
                               text=True, capture_output=True, check=True).stdout.strip()
        return state

    assert stands() == 't|active', stands()
    # Somebody else holds the row of the rule. What others see of the app may not run ahead of its rule meanwhile.
    holder = subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
    holder.stdin.write(f"BEGIN; SELECT 'held' FROM kernel_evaluator_registry WHERE port_id='{rule}' FOR UPDATE;\n")
    holder.stdin.flush()
    assert holder.stdout.readline().strip() == 'held'
    with ThreadPoolExecutor(1) as pool:
        app = desk.live(m['id'])
        change = pool.submit(desk.call, f"/api/apps/{m['id']}", {'active': False, 'revision': app['revision']}, 200, 'PUT')
        try:
            time.sleep(2)
            assert not change.done() and stands() == 't|active', stands()
        finally:
            holder.communicate('COMMIT;\n', timeout=30)
        change.result(timeout=60)
    assert stands() == 'f|retired', stands()
    desk.call(f"/api/apps/{m['id']}", {'active': True, 'revision': desk.live(m['id'])['revision']}, method='PUT')
    assert stands() == 't|active', stands()

    bundle = desk.call('/api/merchant/commerce/glass/handover/export', {})
    assert [e['portId'] for e in bundle['evaluators']] == [rule], bundle['evaluators']
    taken = other.call('/api/merchant/commerce/glass/handover/import', bundle)
    assert taken['counts']['evaluators'] == 0 and taken['priceRulesOfApps'] == [f'{rule}@1.0.0'], taken
    assert not any(e['portId'] == rule for e in other.call('/api/merchant/commerce/eis/evaluators')['evaluators'])
    print('PASS an app and its price rule change in one transaction, and a handover names the rule of an app instead of bringing it without the app')


def deliveries(desk, url):
    """An update waits for a transaction that locked the shop and reads the package next, as an event delivery does."""
    m = named(RETURNS, 'orderly')
    desk.call('/api/apps', consent({'manifest': m}))
    m['version'] = '1.1.0'
    name = url.rsplit('/', 1)[1].split('?')[0]
    command = psql(os.environ['TEST_DB_CONTAINER'], urlsplit(url).username, name, '-v', 'ON_ERROR_STOP=1', '-qtA')
    delivery = subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
    delivery.stdin.write(f"BEGIN; SELECT 'held' FROM tenants WHERE id='{desk.tenant}' FOR UPDATE;\n")
    delivery.stdin.flush()
    assert delivery.stdout.readline().strip() == 'held'
    with ThreadPoolExecutor(1) as pool:
        update = pool.submit(desk.call, '/api/apps', consent({'manifest': m}))
        time.sleep(3)
        waited = not update.done()
        read, problem = delivery.communicate(f"SELECT version FROM app_packages WHERE tenant='{desk.tenant}' AND id='{m['id']}' FOR SHARE; COMMIT;\n", timeout=30)
        assert waited and delivery.returncode == 0 and read.strip() == '1.0.0', (waited, read, problem)
        assert update.result(timeout=60)['version'] == '1.1.0'
    print('PASS an app update and an event delivery take the shop and the package in the same order, so neither ends the other')


def database(desk, build, url):
    """The database refuses an author as reviewer and shows reviews to their shop only."""
    name = url.rsplit('/', 1)[1].split('?')[0]
    login = urlsplit(url).username

    def sql(text):
        return subprocess.run(psql(os.environ['TEST_DB_CONTAINER'], login, name, '-v', 'ON_ERROR_STOP=1', '-tA'), input=text, text=True, capture_output=True)

    copied = sql(f"INSERT INTO developer_reviews(tenant,id,build_id,build_digest,app,role,outcome,judged_by,reviewer,author,instruction,instruction_sha256,findings,evidence,requested_by) "
                 f"SELECT tenant,'copy',build_id,build_digest,app,role,outcome,judged_by,author,author,instruction,instruction_sha256,findings,evidence,requested_by "
                 f"FROM developer_reviews WHERE build_id='{build['id']}' LIMIT 1;")
    assert copied.returncode != 0 and 'developer_reviews_reviewer_check' in copied.stderr, copied.stderr
    forced = sql("SELECT relname, relrowsecurity AND relforcerowsecurity FROM pg_class WHERE relname IN ('developer_jobs','developer_reviews','developer_modules') ORDER BY 1;")
    assert forced.stdout.split() == ['developer_jobs|t', 'developer_modules|t', 'developer_reviews|t'], forced.stdout
    print('PASS the database refuses a review by the author of the build, and the three tables force row security')


def main():
    model = Model()
    with studio('app_release_reviews', model.url) as (api, url):
        desk, other = Desk(api, 'reviews'), Desk(api, 'reviews-other')
        # The runner works for the first shop only; the second one shows what happens without it.
        with runner(api.base, desk.tenant):
            build = five(desk, other)
            findings(desk, build)
            missing(desk)
            judges(desk, model)
            configurator(desk)
        price_rules(desk, other, url)
        deliveries(desk, url)
        measured_by_others(api, other)
        database(desk, build, url)


if __name__ == '__main__':
    main()
