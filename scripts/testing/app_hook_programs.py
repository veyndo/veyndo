#!/usr/bin/env python3
"""App Studio compiles and writes checkout rules: the locked container, the hook language against plain JavaScript,
frozen examples no code author can change, and recorded answers of a local model from the brief to the checkout.

Starts its own server, database and signed runner. Needs Docker with `node:24-bookworm-slim` and the browser driver."""
import copy
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'scripts'))

from testing.app_hook_cases import KINDS, REFUSED, RULES, STOPPED, as_javascript, carts, rule  # noqa: E402
from testing.app_hook_live import RECORDED, SECOND, judged  # noqa: E402
from testing.app_reviews import CLAIM, RUNNER, claimed, signed  # noqa: E402
from testing.app_studio_server import MODEL, Model, runner, studio  # noqa: E402
from testing.reuse_hook import rule_taken  # noqa: E402
from testing import runner_leases  # noqa: E402

PRICING = json.loads((ROOT / 'extensions/apps/snapshot-pricing/manifest.json').read_text())


def package(component, examples, program=None):
    """A rule with one record it may read; the examples are the caller's."""
    m = copy.deepcopy(PRICING)
    m.update(permissions=['commerce.hooks', 'data.read'], entities=[RULES], actions=[], slots=[])
    m['commerceHooks'] = {'source': component, 'hooks': KINDS, 'records': [{'entity': 'rules', 'id': 'main'}]}
    if program:
        m['commerceHooks']['program'] = {'language': 'typescript', 'source': program}
    m['capability']['examples'] = examples
    return m


def build(shop, api, source, language='typescript', expected=200):
    return api.call('/api/developer/hooks/build', {'language': language, 'source': source}, shop['headers'], expected)


def bench(shop, api, manifest):
    return api.call('/api/developer/examples', {'manifest': manifest}, shop['headers'])


def language(shop, api):
    """Every construct of the two fixture programs answers as the same program does in plain JavaScript."""
    wrong = total = 0
    for name in ('language', 'host'):
        source = (ROOT / f'fixtures/app-hooks/{name}.ts').read_text()
        built = build(shop, api, source)
        assert built['state'] == 'done' and built['problem'] is None, built
        for seed in range(6):
            examples = carts(f'{name}{seed}', 6)
            for example, answer in zip(examples, as_javascript(source, examples), strict=True):
                example['expected'] = answer
            for case in bench(shop, api, package(built['component'], examples))['examples']:
                total += 1
                if not case['passed']:
                    wrong += 1
                    print('DIFFERENT', name, json.dumps({k: case[k] for k in ('expected', 'observed', 'error')}, ensure_ascii=False))
    assert wrong == 0 and total == 72, (wrong, total)
    # The comparison has to be able to fail.
    examples = carts('control', 6)
    for example, answer in zip(examples, as_javascript(source, examples), strict=True):
        off_by_one = {**answer['adjustment'], 'minor': answer['adjustment']['minor'] + 1}
        example['expected'] = {**answer, 'accepted': not answer['accepted']} if example['hook'] == 'validation' else {**answer, 'adjustment': off_by_one}
    assert not any(case['passed'] for case in bench(shop, api, package(built['component'], examples))['examples'])
    print(f'PASS {total} random carts: the compiled component answers like the same program in plain JavaScript, and a changed expectation fails every time')


def refusals(shop, api):
    """An author reads what is wrong with the program; nothing outside of the declared host exists."""
    for name, source, message in REFUSED:
        built = build(shop, api, source)
        assert built['component'] is None and built['problem']['author'] is True and message in built['problem']['detail'], (name, built)
    plain = carts('plain', 1)[0]
    plain.update(hook='price', expected={'adjustment': plain['snapshot']['subtotal'], 'accepted': True, 'reasonCode': 'x'})
    plain['snapshot']['subtotal'] = {'minor': 100, 'currency': 'EUR', 'scale': 2}
    for name, source in STOPPED:
        built = build(shop, api, source)
        assert built['component'], (name, built)
        case = bench(shop, api, package(built['component'], [plain]))['examples'][0]
        assert case['observed'] is None and case['error'], (name, case)
    build(shop, api, 'x' * 20_000, expected=400)
    build(shop, api, rule('1'), language='python', expected=400)
    print(f'PASS {len(REFUSED)} programs outside of the hook language are refused with the reason, {len(STOPPED)} are stopped by the sandbox, oversized and foreign sources never reach the container')


def brief(shop, api, prompt, expected=200, locale='en-GB', path='/api/developer/briefs', **more):
    body = {'environment': shop['stage'], 'prompt': prompt, 'inference': {'provider': 'ollama', 'model': MODEL}, **more}
    return api.call(path, body, {**shop['headers'], 'x-commerce-locale': locale}, expected)


def builds(shop, api):
    return api.call('/api/developer', headers=shop['headers'])['builds']


def recorded(api, model):
    """Answers a local model gave in real runs lead from the brief to the same result again."""
    kept = {path.stem: json.loads(path.read_text()) for path in sorted(RECORDED.glob('*.json'))}
    assert {run['passed'] for run in kept.values()} == {True, False}, 'A good and a failed run belong to the recording'
    stored = {}
    for name, run in kept.items():
        shop = api.owner(name.replace('_', '-'))
        model.says(*[answer['answer'] for answer in run['answers']])
        before = len(model.asked)
        out = brief(shop, api, run['brief'], 200 if run['passed'] else 400)
        asked = [request['messages'][0]['content'].split(']')[0].removeprefix('[prompt:') for request in model.asked[before:]]
        assert asked == [answer['prompt'] for answer in run['answers']] and not model.answers, (name, asked)
        if not run['passed']:
            # The frozen examples caught every program of this run, so nothing was stored.
            assert out['errors'][0]['pointer'] == '/capability/examples' and not builds(shop, api), out
            continue
        assert out['outcome'] == 'build' and out['origin'] == 'model' and out['state'] == 'draft', sorted(out)
        assert judged(api, shop, out['manifest'], SECOND[name][1]) == [], name
        evidence = out['designEvidence']['hook']
        assert (evidence['program']['provider'], evidence['program']['model']) == ('ollama', MODEL), evidence
        assert evidence['program']['attempts'] == asked.count('app-hook-program@1'), evidence
        assert evidence['examples'] == len(out['manifest']['capability']['examples']) >= 3
        assert out['manifest']['commerceHooks']['program']['language'] == 'typescript'
        stored[name] = (shop, out)
    print(f"PASS recorded answers of {kept[name]['model']}: {len(stored)} briefs became rules that also decide hand-written carts, {len(kept) - len(stored)} missed its examples three times and stored nothing")
    return stored


def frozen(api, model, shop, out):
    """The examples of a rule stay as they are for everyone who writes its code."""
    manifest = out['manifest']
    examples, program = manifest['capability']['examples'], manifest['commerceHooks']['program']['source']
    assert 'const DISCOUNT' in program or '100' in program, program
    twice = program.replace('100', '200')
    # The program run may only answer a program; examples it sends along are not even read.
    changed = copy.deepcopy(examples)
    for example in changed:
        adjustment = example['expected']['adjustment']
        adjustment['minor'] = min(adjustment['minor'] * 2, example['snapshot']['subtotal']['minor'])
    model.says({'approach': 'Two euros', 'program': twice, 'examples': changed}, {'approach': 'One euro', 'program': '// Checked again.\n' + program})
    revised = brief(shop, api, 'Check the program again', path='/api/developer/generate', mode='hook', examples='keep', manifest=manifest, parent=out['digest'])
    assert revised['manifest']['capability'] == manifest['capability'] and revised['designEvidence']['hook']['program']['attempts'] == 2, revised['designEvidence']
    assert 'missed these examples' in revised['designEvidence']['hook']['program']['corrections'][0]
    assert revised['manifest']['commerceHooks']['program']['source'].startswith('// Checked again.')

    # A coding agent may change code or add examples, but never what the code has to meet.
    component = build(shop, api, twice)['component']
    count = len(builds(shop, api))

    def version(number, code=None, cases=None):
        m = copy.deepcopy(manifest)
        m['version'] = number
        if code:
            m['commerceHooks'].update(source=code[1], program={'language': 'typescript', 'source': code[0]})
        if cases:
            m['capability']['examples'] = cases
        return m

    def agent(m, expected=200, headers=shop['headers'], **more):
        body = {'environment': shop['stage'], 'prompt': 'Agent revision', 'manifest': m, 'summary': m['name'], **more}
        return api.call('/api/developer/import', body, headers, expected)

    def held(answer):
        assert answer['errors'][0]['detail'].startswith('The examples are frozen for the author of the code'), answer

    both = version('9.0.0', (twice, component), changed)
    for origin in ({}, {'parent': out['digest']}, {'start': {}}, {'start': manifest}):
        held(agent(both, 409, **origin))
    # Fewer examples now would let the next version change the code against what is left.
    fewer = copy.deepcopy(revised['manifest'])
    fewer.update(version='9.0.0', capability={**fewer['capability'], 'examples': examples[1:]})
    held(agent(fewer, 409))
    # A key acts for software: it cannot call its version the work of a person, on no way that stores or starts from one.
    key = api.call('/api/workspace/integrations', {'name': 'Coding agent', 'expiresInDays': 1, 'permissions': [
        'developer.read', 'developer.manage', 'catalog.read', 'catalog.write', 'settings.write']}, shop['headers'])['key']
    software = {'x-tenant': shop['tenant'], 'Authorization': f'Bearer {key}'}
    held(agent(both, 409, software, origin='person'))
    asked = len(model.asked)
    held(api.call('/api/developer/generate', {'environment': shop['stage'], 'prompt': 'Two euros', 'mode': 'hook', 'examples': 'keep', 'manifest': both,
                                             'inference': {'provider': 'ollama', 'model': MODEL}}, software, 409))
    assert len(model.asked) == asked, 'The model wrote against examples the caller left over'
    rpc = {'jsonrpc': '2.0', 'id': 1, 'method': 'tools/call', 'params': {'name': 'developer.import', 'arguments': {
        'environment': shop['stage'], 'prompt': 'Agent revision', 'manifest': both, 'summary': both['name'], 'origin': 'person'}}}
    assert api.call('/mcp', rpc, shop['headers'])['result']['isError'] is True
    missed = agent(version('9.0.0', (twice, component)), 400)['errors'][0]
    assert missed['pointer'].startswith('/capability/examples/'), missed
    # The program that is shown has to be the one that runs.
    swapped = agent(version('9.0.0', (program, component), changed), 400, origin='person')['errors'][0]
    assert swapped['pointer'] == '/commerceHooks/program', swapped
    assert len(builds(shop, api)) == count
    proposal = agent(version('8.0.0'), headers=software, parent=revised['digest'])
    assert proposal['origin'] == 'agent', proposal['origin']
    canvas = {'environment': shop['stage'], 'manifest': version('8.0.0', (twice, component), changed)}
    held(api.call(f"/api/developer/builds/{proposal['id']}/merge", canvas, software, 409))
    # A person decides what the rule means, and may change both.
    decided = agent(both, origin='person')
    assert decided['manifest']['capability']['examples'] == changed and decided['origin'] == 'person'
    # From then on these examples hold, also for an agent that names an older version as its start.
    held(agent(version('9.1.0'), 409, parent=out['digest']))
    print('PASS the author of a program cannot change its examples: not in the program run, not as a coding agent over HTTP or MCP, not in two steps, by a merge or with the word of a key, whatever version it names; a person can')


def outcomes(api, model):
    """A condition no fact at checkout decides is told to the merchant in the own language."""
    shop = api.owner('outcomes')
    contract = {'asked': [{'condition': 'nur montags', 'data': 'none', 'decidedBy': 'unknown_at_checkout'}], 'assumptions': [], 'examples': [],
                'intent': {}, 'name': {}, 'summary': {}}
    rule_brief = {'analysis': '', 'answer': 'build', 'entry': '', 'kind': 'rule', 'reason': ''}
    model.says(rule_brief, contract)
    refused = brief(shop, api, 'Montags 5 Prozent Rabatt', locale='de-DE')
    assert refused['outcome'] == 'not_possible' and refused['reason'].endswith('nur montags') and refused['reason'].startswith('Eine Regel'), refused
    assert not builds(shop, api)
    print('PASS a condition the checkout does not know is named in the language of the merchant and nothing is stored')


def checkout(api, shop, out):
    """The recorded rule changes a real cart of the private stage and nothing in the live shop."""
    stage = {**shop['headers'], 'x-tenant': shop['stage']}
    api.call(f"/api/developer/builds/{out['id']}/stage", {'approve': True, 'digest': out['digest']}, shop['headers'])

    def bought(headers, quantity):
        cart = api.call('/store-api/checkout/cart', {}, headers)
        cart = api.call('/store-api/checkout/cart/line-item', {'items': [{'referencedId': 'mug', 'quantity': quantity}]}, {**headers, 'sw-context-token': cart['token']})
        return cart['appHookOutcomes']

    few, many = bought(stage, 9), bought(stage, 10)
    assert [o['minor'] for o in few] == [0] and [o['minor'] for o in many] == [1000], (few, many)
    assert bought({'x-tenant': shop['tenant']}, 10) == []
    print('PASS the rule a model wrote takes 10.00 off ten pieces in the private stage, nothing off nine, and leaves the live shop alone')


def signatures(api, shop):
    """Only the holder of the runner key gets work or stores a result."""
    body = {'runnerId': RUNNER, 'tenant': shop['tenant']}
    signed(api.base, CLAIM, '', body, 401, key='another-key')
    api.call(CLAIM, body, shop['headers'], 401)
    assert claimed(api.base, shop['tenant']) is None
    print('PASS the runner routes refuse a wrong key and a merchant session')


def unattended(api, shop):
    """Without a runner the caller is told what is missing instead of waiting for ever."""
    refused = build(shop, api, rule('7'), expected=503)['errors'][0]
    assert 'scripts/glass_qa_runner.py' in refused['detail'] and refused['pointer'] == '/commerceHooks/program', refused
    print('PASS a build without a working runner ends with the command that starts one')


def main():
    subprocess.run(['node', 'scripts/hooks/toolchain.mjs'], cwd=ROOT, check=True)
    model = Model()
    with studio('app_hook_programs', model.url) as (api, database):
        with runner(api.base):
            shop = api.owner('hooks')
            language(shop, api)
            refusals(shop, api)
            stored = recorded(api, model)
            checkout(api, *stored['bulk_euro'])
            rule_taken(api, database, model, *stored['bulk_euro'])
            frozen(api, model, *stored['bulk_euro'])
            outcomes(api, model)
            signatures(api, shop)
        unattended(api, shop)
        runner_leases.verify(api, database)


if __name__ == '__main__':
    main()
