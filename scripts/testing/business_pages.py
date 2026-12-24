"""Pages a business made with Glass, on the way from one installation to another.

At the first installation a small hire shop has three pages that are live after their own measurement: a storefront page somebody wrote, a generated page
for another website with one area somebody edited, and a Studio page with a source nobody can read. What leaves is what such a page is made from. At the
second installation nobody can build a page until its operator sets up the page verifier; everything else of the business arrives all the same. Then the
shop builds a page itself, the real verifier measures it in a browser, and a person puts it online. Synthetic data only.
"""
import json
from pathlib import Path

from . import business_files as files
from . import published_sale
from .app_approval import consent
from .business_records import Shop
from .moving_business import GLASS, measure
from .packaged_business import goods, notes, words

PACKAGES = '/api/business-packages'
PAGES = f'{PACKAGES}/pages'
HIRE = 'tool-hire'
BLUEPRINT = Path(__file__).parents[2] / 'profiles/dtc-retail/blueprint.json'
STOREFRONT, WEBSITE, STUDIO = 'surface:storefront', 'surface:embed', 'surface:admin'
EDITED = 'src/index.html::headline'
HEADLINE = 'Tools for <em>one weekend</em>'
MAIL = 'counter@tool-hire.example.test'
SOURCE = 'src/App.tsx'
APP = """import { useState } from "react";
import { createFrameBridge, readFrameData, type FrameAction } from "@veyndo/headless";
import "./app.css";

const bridge = createFrameBridge();
const actions = readFrameData<FrameAction[]>("vy-actions", []);
const operations = readFrameData<{ operation: string }[]>("vy-operations", []);

export function App() {
  const [receipt, setReceipt] = useState("no result yet");
  const offered = (operation: string) => actions.find((candidate) => candidate.verb === operation);
  const run = async (operation: string) => {
    const action = offered(operation);
    if (!action) return setReceipt(operation + " is not available");
    setReceipt(JSON.stringify(await bridge.execute(action, { ...action.defaults })));
  };
  return (
    <main>
      <h1>Borrow a tool for the weekend</h1>
      <p>Ask us: %s</p>
      {operations.map(({ operation }) => (
        <button key={operation} type="button" data-operation={operation} aria-disabled={!offered(operation)} onClick={() => void run(operation)}>
          {operation}
        </button>
      ))}
      <pre data-testid="glass-receipt">{receipt}</pre>
    </main>
  );
}
"""
STYLE = """body { margin: 0; font: 16px system-ui; color: #111; background: #fff; }
main { padding: 16px; }
button { display: block; margin: 0 0 12px; padding: 10px 16px; }
pre { white-space: pre-wrap; overflow-wrap: anywhere; }
"""


def passed(text):
    print('PASS', text, flush=True)


def reason(refused):
    return refused['errors'][0]['pointer'].split('/')[2]


def live(host, shop):
    """What stands on every surface of a shop."""
    return {surface: host.call(f'{GLASS}active?surface={surface}', headers=shop.owner)['deployment'] for surface in ('storefront', 'embed', 'admin')}


def may_act(host, shop):
    """The shop lets its owner act over the kernel. A page offers what the person who has it built may do, and a mandate belongs to no package."""
    person = {'id': '@self', 'partyRef': '@self', 'displayKind': 'operator', 'active': True}
    mandate = {'id': 'mandate-self', 'principalId': '@self', 'role': 'merchant', 'allowedActions': ['*'], 'active': True}
    host.call('/api/merchant/commerce/eis/setup', {'principals': [person], 'mandates': [mandate]}, shop.owner)


def build(host, shop, model, surface, brand='Weekend Tools', **wishes):
    """A page of a model as the shop asks for it; it waits for the page verifier then."""
    body = {'role': 'builder', 'modelLockId': model, 'brandName': brand, 'directionId': 'utilitarian', 'surface': surface, **wishes}
    return host.call(f'{GLASS}runs', body, shop.owner)


def write(host, shop, model, surface, operations, app, **more):
    """A page somebody wrote, with a button for each of these operations."""
    sources = {SOURCE: app, 'src/app.css': STYLE, 'src/operations.json': json.dumps([{'operation': one} for one in operations]), **more}
    return build(host, shop, model, surface, customFiles=sources)


def put_online(host, shop, pages):
    """Lets the real verifier measure these pages and puts each one on its surface; returns the digests by surface."""
    measured = measure(host, shop.id)
    # A written page is complete once the verifier built it, and has the digest of that document.
    digests = {surface: host.call(f"{GLASS}runs/{page['run']['id']}", headers=shop.owner)['run']['candidateDigest'] for surface, page in pages.items()}
    assert set(digests.values()) <= measured, (digests, measured)
    for surface, digest in digests.items():
        host.call(f'{GLASS}promote', {'role': 'operator', 'surface': surface, 'expectedActiveDigest': None, 'candidateDigest': digest}, shop.owner)
    found = live(host, shop)
    assert {surface: found[surface]['activeDigest'] for surface in digests} == digests, found
    return digests


class Hire(Shop):
    """The shop that made the pages."""

    def __init__(self, host, name):
        super().__init__(host.call, name)
        self.host = host
        text = words('A drill for one weekend', 'Ein Bohrer für ein Wochenende', 'Un taladro para un fin de semana', 'Une perceuse pour un week-end')
        drill = goods(self, words('Drill', 'Bohrmaschine', 'Taladro', 'Perceuse'), text, 18.0)
        published_sale.publish(self.call, self.owner, HIRE, [published_sale.part(published_sale.GOODS, drill)])
        settings = host.call('/api/merchant/commerce', headers=self.owner)
        settings['data']['activeBusinessModels'] = [{'id': HIRE, 'version': '1.0.0'}]
        host.call('/api/merchant/commerce', settings, self.owner, method='PUT')
        may_act(host, self)

    def pages(self):
        """Three pages, each measured before it goes live."""
        host, model = self.host, f'{HIRE}@1.0.0'
        website = build(host, self, model, 'embed')
        operations = website['run']['checks']['mandatoryOperations']
        edit = {'targetFile': 'src/index.html', 'selectedRegion': 'headline', 'instruction': 'Warmer headline', 'replacement': HEADLINE}
        website = host.call(f"{GLASS}artifacts/{website['artifact']['digest']}/studio-edit", edit, self.owner)
        packed = f'export const picture = "{"QUJD" * 300}";\n'
        return put_online(host, self, {
            'embed': website, 'storefront': write(host, self, model, 'storefront', operations, APP % MAIL),
            'admin': write(host, self, model, 'admin', [*operations, 'submit_attestation'], APP % 'at the counter', **{'src/picture.ts': packed})})


def leave(source, publisher, mark):
    """The package of the shop with its pages: what somebody wrote, never the document the installation built and signed."""
    shop = Hire(source, f'hire-{mark}')
    digests = shop.pages()
    asked = {'publisher': publisher.name, 'name': 'weekend-tools', 'version': '1.0.0', 'together': ['terms'], 'card': {'title': words(*['Weekend tools'] * 4), 'license': 'MIT'}}
    preview = source.call(f'{PACKAGES}/preview', asked, shop.owner)
    units = {unit['key']: unit for unit in preview['units']}
    assert {key for key in units if key.startswith('surface:')} == {STOREFRONT, WEBSITE}, [*units]
    assert {'key': STUDIO, 'reason': 'unreadable'} in preview['left'], preview['left']
    waiting = {(finding['pointer'], finding['reason']) for finding in units[STOREFRONT]['findings']}
    at = '/files/' + SOURCE.replace('/', '~1')
    assert {(at, 'freeText'), (at, 'mailAddress')} <= waiting, waiting
    # Reading the texts of the business together says nothing about the address of a person in a source.
    read = {**asked, 'together': ['terms', 'freeText']}
    preview = source.call(f'{PACKAGES}/preview', read, shop.owner)
    stuck = {(unit['key'], finding['reason']) for unit in preview['units'] for finding in unit['findings'] if 'choice' not in finding}
    assert stuck == {(STOREFRONT, 'mailAddress')}, stuck
    refused = source.call(f'{PACKAGES}/export', {'business': read, 'digest': preview['digest'], 'approve': True}, shop.owner, 409)
    assert reason(refused) == 'mailAddress', refused
    decided = {**read, 'decisions': {STOREFRONT: [{'pointer': at, 'reason': 'mailAddress', 'choice': {'as': 'release'}}]}}
    preview = source.call(f'{PACKAGES}/preview', decided, shop.owner)
    assert preview['open'] == 0, preview
    packed = source.call(f'{PACKAGES}/export', {'business': decided, 'digest': preview['digest'], 'approve': True}, shop.owner)['files']
    page, website = files.unit(packed, STOREFRONT), files.unit(packed, WEBSITE)
    assert set(page) == {'surface', 'model', 'direction', 'brandName', 'locale', 'files'} and page['model'] == f'{HIRE}@1.0.0', page
    assert set(page['files']) == {SOURCE, 'src/app.css', 'src/operations.json'} and page['files'][SOURCE] == APP % MAIL, [*page['files']]
    assert website['regions'] == {EDITED: {'kind': 'manual', 'content': HEADLINE + '\n'}} and 'files' not in website, website
    texts = ''.join(packed.values())
    for word in (*digests.values(), shop.id, 'dist/index.html', 'Content-Security-Policy', 'QUJDQUJD'):
        assert word not in texts, 'A document this installation built stands in the package'
    # A document that is not the one this installation signed says nothing about what anybody built.
    source.sql(f"UPDATE glass_experience_artifacts SET direction_id='editorial' WHERE tenant='{shop.id}' AND digest='{digests['embed']}'")
    left = source.call(f'{PACKAGES}/preview', decided, shop.owner)['left']
    assert {'key': WEBSITE, 'reason': 'unsealed'} in left, left
    passed('A page made with Glass leaves as what somebody wrote for it, one decision for each source; a page with a source nobody can read stays and the preview says so')
    return publisher.sign(packed)


def stays_with_its_model(source, mark):
    """A model published without a definition of its own cannot leave, so the page that sells it stays as well and no package names a model it does not hold."""
    shop, model = Shop(source.call, f'counter-{mark}'), 'counter-sale@1.0.0'
    may_act(source, shop)
    source.call('/api/apps', consent({'manifest': notes()}), shop.owner)
    blueprint = json.loads(BLUEPRINT.read_text(encoding='utf-8'))
    offer = {'id': 'counter', 'modelLockId': model, 'offerVersion': 1, 'parameters': {'unitMinor': 2500, 'currency': 'EUR'}, 'active': True}
    pool = {'id': 'counter', 'owner': 'merchant', 'kind': 'stock', 'resourceId': 'counter', 'rev': 1, 'capacity': 20, 'unit': 'unit'}
    published = {'pools': [pool], 'blueprints': [{**blueprint, 'modelId': 'counter-sale', 'version': '1.0.0'}], 'offers': [offer]}
    source.call('/api/merchant/commerce/eis/setup', published, shop.owner)
    put_online(source, shop, {'storefront': build(source, shop, model, 'storefront')})
    asked = {'publisher': 'werkstatt', 'name': 'counter', 'version': '1.0.0', 'card': {'title': words(*['Counter'] * 4), 'license': 'MIT'}}
    preview = source.call(f'{PACKAGES}/preview', asked, shop.owner)
    assert [unit['key'] for unit in preview['units']] == ['app:workshop_notes'], preview['units']
    left = {one['key']: one['reason'] for one in preview['left']}
    assert (left[f'model:{model}'], left[STOREFRONT]) == ('undefined', 'unsold'), left
    refused = source.call(f'{PACKAGES}/preview', {**asked, 'with': [STOREFRONT]}, shop.owner, 400)
    assert STOREFRONT in refused['errors'][0]['detail'], refused
    passed('A page whose model cannot leave stays with it, and the preview names both')


def arrive(target, receiver, package, publisher, at_rest, untouched):
    """An installation without a page verifier says so before anything is written, and the rest of the business arrives."""
    head = files.value(package[files.HEAD])
    review = receiver.review(package)
    states = {unit['key']: (unit['state'], unit.get('reason')) for unit in review['units']}
    assert review['against'] == [] and states[STOREFRONT] == states[WEBSITE] == ('new', 'buildHost'), states
    assert {why for key, (_, why) in states.items() if not key.startswith('surface:')} == {None}, states
    shown = {(ask['unit'], ask['pointer'], ask['value']) for ask in review['asks'] if ask['kind'] == 'code'}
    written = {(STOREFRONT, '/files/' + name.replace('/', '~1'), text) for name, text in files.unit(package, STOREFRONT)['files'].items()}
    assert shown == written | {(WEBSITE, '/regions/' + EDITED.replace('/', '~1') + '/content', HEADLINE + '\n')}, shown
    before = at_rest(target)

    def refused(case, why, sent, status=400, **stated):
        for answer in ([receiver.review(sent, expected=status)] if status == 400 else []) + [receiver.take(sent, review, expected=status, **stated)]:
            assert reason(answer) == why, (case, answer)
        untouched(target, before, case)

    def other(edit, unit=STOREFRONT):
        return publisher.sign(files.changed(package, unit, edit))

    source = next(unit['file'] for unit in head['units'] if unit['key'] == STOREFRONT)
    refused('a changed byte in a source', 'digest', {**package, source: package[source].replace('for the weekend', 'for the weekenb', 1)})
    refused('a source that reaches for another program', 'invalid', other(lambda page: page['files'].update({SOURCE: 'eval("1");\n'})))
    refused('a document somebody else built', 'invalid', other(lambda page: page['files'].update({'dist/index.html': '<html></html>'})))
    refused('a page with a field no list names', 'unknownField', other(lambda page: page.update(signature='signed elsewhere')))
    refused('a page of a model the package does not bring', 'invalid', other(lambda page: page.update(model='other@1.0.0')))
    refused('a source nobody can read', 'invalid', other(lambda page: page['files'].update({'src/picture.ts': f'export const a = "{"A" * 1200}";\n'})))
    refused('an area the page does not have', 'invalid', other(lambda page: page['regions'].update({'src/index.html::nowhere': {'kind': 'manual', 'content': 'x'}}), WEBSITE))
    unread = next(ask['id'] for ask in review['asks'] if ask['kind'] == 'code')
    refused('a source nobody approved', 'code', package, 409, approved=[ask['id'] for ask in review['asks'] if ask['id'] != unread])

    taken = receiver.take(package, review)
    assert taken['pages'] == [{'key': key, 'reason': 'buildHost'} for key in (WEBSITE, STOREFRONT)], taken['pages']
    assert f'model:{HIRE}@1.0.0' in taken['written'] and not {STOREFRONT, WEBSITE} & {*taken['written']}, taken['written']
    receiver.release(receiver.sandbox)
    shop = receiver.shop
    models = target.call('/store-api/commerce/models', headers=shop.public)['models']
    assert HIRE in {one['id'] for one in models}, models
    assert set(live(target, shop).values()) == {None}
    listed = target.call(PAGES, headers=shop.owner)
    assert listed['verifier']['configured'] is False, listed['verifier']
    assert {(page['definition']['surface'], page['run'], page['live'], page['activeDigest']) for page in listed['pages']} == {
        ('storefront', None, False, None), ('embed', None, False, None)}, listed['pages']
    found = page_of(listed, 'storefront')
    assert found['definition'] == files.unit(package, STOREFRONT) and (found['publisher'], found['name']) == (publisher.name, 'weekend-tools')
    assert reason(target.call(PAGES, wanted(found), shop.owner, 409)) == 'buildHost'
    passed('An installation without a page verifier names the pages it cannot build before anything is written; their sources are approved like a right, and the rest of the business arrives and sells')


def page_of(listed, surface):
    return next(page for page in listed['pages'] if page['definition']['surface'] == surface)


def wanted(page, **more):
    """The build of a page somebody looked at."""
    return {'publisher': page['publisher'], 'name': page['name'], 'surface': page['definition']['surface'], 'digest': page['digest'], 'approve': True, **more}


def built_here(target, receiver, package):
    """The shop builds what arrived, its own verifier measures it, and only a person puts it online."""
    shop = receiver.shop

    def listed(surface):
        return page_of(target.call(PAGES, headers=shop.owner), surface)

    def online(page, expected=200):
        body = {'role': 'operator', 'surface': page['definition']['surface'], 'expectedActiveDigest': page['activeDigest'], 'candidateDigest': page['run']['candidateDigest']}
        return target.call(f'{GLASS}promote', body, shop.owner, expected)

    may_act(target, shop)
    page = listed('storefront')
    assert reason(target.call(PAGES, wanted(page, approve=False), shop.owner, 409)) == 'review'
    assert reason(target.call(PAGES, wanted(page, digest='a' * 64), shop.owner, 409)) == 'page'
    assert reason(target.call(PAGES, wanted(page, surface='admin'), shop.owner, 409)) == 'page'
    # Nobody without a session reaches a private sandbox, the page verifier neither, so no page waits there for a measurement.
    sandbox = {**shop.owner, 'x-tenant': receiver.environment('Another try')}
    assert page_of(target.call(PAGES, headers=sandbox), 'storefront')['digest'] == page['digest']
    assert reason(target.call(PAGES, wanted(page), sandbox, 409)) == 'live'
    wish = {'role': 'builder', 'modelLockId': f'{HIRE}@1.0.0', 'surface': 'storefront'}
    assert reason(target.call(f'{GLASS}runs', wish, sandbox, 409)) == 'live'
    reader = shop.key('channels.read')
    assert target.call(PAGES, headers=reader)['pages'] and target.call(PAGES, wanted(page), reader, 403)
    queued = target.call(PAGES, wanted(page, brandName='Werkzeug am Samstag'), shop.owner)
    target.call(PAGES, wanted(listed('embed')), shop.owner)
    assert queued['run']['state'] == 'queued' and queued['promotion']['allowed'] is False, queued
    page = listed('storefront')
    assert (page['run']['id'], page['live'], page['promotion']['allowed']) == (queued['run']['id'], False, False), page
    online(page, 409)
    assert set(live(target, shop).values()) == {None}
    measured = measure(target, shop.id)
    for surface in ('storefront', 'embed'):
        page = listed(surface)
        assert page['run']['candidateDigest'] in measured and page['promotion']['allowed'] is True, page
        online(page)
        assert listed(surface)['live'] is True and live(target, shop)[surface]['activeDigest'] == page['run']['candidateDigest']
    assert target.call('/store-api/commerce/glass/active?surface=storefront', headers=shop.public)['active'] is True
    sources = target.call(f"{GLASS}artifacts/{listed('storefront')['run']['candidateDigest']}", headers=shop.owner)['artifact']['sourceFiles']
    assert sources[SOURCE] == APP % MAIL and 'Werkzeug am Samstag' in sources['dist/index.html'], [*sources]
    assert HEADLINE in target.call(f"{GLASS}artifacts/{listed('embed')['run']['candidateDigest']}", headers=shop.owner)['artifact']['sourceFiles']['dist/index.html']
    passed('With a page verifier the shop builds the page that arrived under its own name; it goes online only after the measurement of this installation and the word of a person')

    # The shop packs what it has: its own build of a page, and the page nobody touched as its publisher signed it.
    asked = {'publisher': page['publisher'], 'name': page['name']}
    units = {unit['key']: unit['change'] for unit in target.call(f'{PACKAGES}/preview', asked, shop.owner)['units']}
    assert (units[STOREFRONT], units[WEBSITE]) == ('changed', 'same'), units
    review = receiver.review(package)
    assert {unit['state'] for unit in review['units'] if unit['key'] in (STOREFRONT, WEBSITE)} == {'same'}, review['units']
    passed('What was built here leaves as the definition of this shop, and the same package brings nothing new')


def locks_stay(target, receiver):
    """What the shop locked on the page that is online gives way to a page that arrived only when a person says so."""
    shop = receiver.shop
    active = live(target, shop)['storefront']['activeDigest']
    areas = {'storefront': {'brandHero': '<strong>Since 1987</strong>'}, 'embed': {'headline': HEADLINE}}
    built = {surface: build(target, shop, f'{HIRE}@1.0.0', surface, 'Own shop', lockedOverrides=locked)['artifact']['digest'] for surface, locked in areas.items()}
    assert measure(target, shop.id) == {*built.values()}
    for surface, digest in built.items():
        before = live(target, shop)[surface]['activeDigest']
        target.call(f'{GLASS}promote', {'role': 'operator', 'surface': surface, 'expectedActiveDigest': before, 'candidateDigest': digest}, shop.owner)
    own = built['storefront']
    page = page_of(target.call(PAGES, headers=shop.owner), 'storefront')
    assert page['live'] is False and page['activeDigest'] == own, page
    # The page that arrived was built and measured before the area was locked; that does not let it take the lock away.
    editor = shop.key('channels.read', 'channels.manage')
    arrived = page['run']['candidateDigest']
    assert arrived == active and page['promotion']['allowed'] is True, page

    def turn(who, way, expected=200, **said):
        asked = {'candidateDigest': arrived, 'expectedActiveDigest': own} if way == 'promote' else {}
        return target.call(f'{GLASS}{way}', {'role': 'operator', 'surface': 'storefront', **asked, **said}, who, expected)

    for way in ('promote', 'rollback'):
        for who, status, why, said in ((editor, 409, 'locked', {}), (shop.owner, 409, 'locked', {}), (editor, 403, 'lockRight', {'allowLockedOverride': True})):
            refused = turn(who, way, status, **said)
            assert reason(refused) == why and 'brandHero' in refused['errors'][0]['detail'], (way, refused)
    assert live(target, shop)['storefront']['activeDigest'] == own
    given = turn(shop.owner, 'rollback', allowLockedOverride=True)
    assert given['deployment']['activeDigest'] == arrived and given['regionOverride']['regions'] == ['brandHero'], given
    assert target.call(f"{GLASS}runs/{page['run']['id']}", headers=shop.owner)['run']['checks']['onlineOverride'] == given['regionOverride']
    assert turn(editor, 'rollback')['deployment']['activeDigest'] == own
    passed('An area locked on the live page stays when an earlier page shall go online or come back, until somebody with the right to change a lock says so')
    # The page for the other website brings the locked words, but nobody would hold them there any more: the same words are no lock.
    website = page_of(target.call(PAGES, headers=shop.owner), 'embed')
    refused = target.call(PAGES, wanted(website), shop.owner, 409)
    assert reason(refused) == 'locked' and 'headline' in refused['errors'][0]['detail'], refused
    given = target.call(PAGES, wanted(website, replace=True), shop.owner)
    assert given['run']['checks']['regionOverride']['regions'] == ['headline'], given['run']['checks']
    kept = target.call(PAGES, wanted(page), shop.owner, 400)
    assert 'brandHero' in json.dumps(kept), kept
    built = target.call(PAGES, wanted(page, replace=True), shop.owner)
    assert built['run']['checks']['regionOverride']['regions'] == ['brandHero'], built['run']['checks']
    target.call(PAGES, wanted(page, replace=True), editor, 403)
    assert live(target, shop)['storefront']['activeDigest'] == own
    passed('An area the shop locked on its page stays until somebody with the right to change it lets it give way, and the run says who did')
