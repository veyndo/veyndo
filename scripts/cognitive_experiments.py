#!/usr/bin/env python3
"""Goals and layout experiments over HTTP, PostgreSQL and Chromium: every visitor, order, capture and refund goes through the server.

A goal states limits, a budget and a deadline; a run that breaks a limit stops; a proved layout is published, watched and
taken back; the step after the budget does not start; a private sandbox proves nothing. The suite owns its server, because
it also kills it in the middle. Buyers and the payment provider are synthetic, so the numbers say nothing about real shops:
`scripts/testing/experiment_shop.py` names the two things the suite sets itself, the mark of a confirmed live payment and
the dates.
"""
import datetime
import json
import os
import signal
import subprocess
import tempfile

from testing.experiment_shop import SIMULATED, Model, Provider, Shop, Visitor, key, together, until
from testing.runtime import ROOT, artifact_path, browser_driver, serve, stop

BASE = os.environ['BASE_URL']
SECRET = 'synthetic-experiment-provider-credential'
DESIGN = {'title': 'Synthetic layout comparison', 'locale': 'en-GB', 'channel': 'default', 'control': 'discovery', 'treatment': 'comparison',
          'currency': 'EUR', 'durationHours': 24, 'settlementDays': 14, 'minimumPerArm': 100, 'outcomeCapMinor': 2000, 'cupedTheta': 0}
# A run of a day and its settlement period are over.
SETTLED = 16
WORKER = 'experiment-autopilot'


def passed(text):
    print('PASS', text, flush=True)


def day(ahead):
    return (datetime.datetime.now(datetime.UTC).date() + datetime.timedelta(days=ahead)).isoformat()


def goal(title, total, step, **fields):
    return {'title': title, 'channel': 'default', 'limits': {'refundRateMaxBps': 2000, 'minimumOrders': 5},
            'budget': {'totalMinor': total, 'stepMinor': step, 'currency': 'EUR'}, 'deadline': day(60), 'watchDays': 7, **fields}


class Server:
    """The suite's own server; `killed` ends it without a chance to finish anything."""

    def __init__(self, provider, model):
        service = {'url': provider.url, 'token': SECRET, 'environment': 'contract-fixture', 'approvalOrigins': ['https://provider.example.test']}
        self.env = {**os.environ, 'PAYMENT_SERVICES': json.dumps({'experiment_fixture': {'1.0.0': service}}),
                    # Eight visitors act side by side.
                    'DB_POOL_MAX': '12', 'OPENAI_API_KEY': 'synthetic-experiment-model', 'OPENAI_BASE_URL': model.url}
        self.runs = 0
        self.start()

    def start(self):
        self.runs += 1
        self.log = artifact_path(f'cognitive-experiments-{self.runs}.log').open('w')
        self.process = serve(self.env, BASE, self.log)

    def killed(self):
        self.process.send_signal(signal.SIGKILL)
        self.process.wait(timeout=20)
        self.log.close()
        self.start()

    def stop(self):
        stop(self.process)
        self.log.close()


def goals(shop):
    return {row['id']: row for row in shop.intelligence('goals')['goals']}


def reserved(shop, goal_id):
    """What the kernel counted for a goal: the list of goals and the mandate's own row say the same."""
    row = goals(shop)[goal_id]
    spent = int(shop.sql("""SELECT m.spent_minor FROM kernel_mandates m JOIN intelligence_goals g ON g.tenant=m.tenant AND g.mandate_id=m.id
        WHERE g.tenant=:'shop' AND g.id=:'goal';""", goal=goal_id))
    assert row['budget']['reservedMinor'] == spent, (row, spent)
    return spent


def stated(shop, value):
    return shop.intelligence('goal.create', {'goal': value, 'approve': True})['id']


def created(shop, goal_id=None, **fields):
    body = {'design': {**DESIGN, **fields}, 'approve': True, **({'goalId': goal_id} if goal_id else {})}
    return shop.intelligence('experiment.create', body)['id']


def row(shop, experiment):
    return next(e for e in shop.intelligence('experiments')['experiments'] if e['id'] == experiment)


def started(shop, experiment, expected=200):
    return shop.intelligence('experiment.start', {'id': experiment, 'revision': row(shop, experiment)['revision'], 'approve': True}, expected)


def decision(shop, experiment, *wanted):
    """Waits for the worker, which looks at experiments every 30 seconds."""
    def reached():
        value = shop.report(experiment)
        return value.get('decision') in wanted and value
    return until(reached, lambda: ('the worker decided', wanted, shop.report(experiment)), 120)


def private_graph(shop):
    """Consent-bound preferences of one session, and a measurement without a goal."""
    first, second = shop.visitors(2, personalization=True)
    graph = {'nodes': [{'id': 'size', 'kind': 'size', 'value': 'M', 'productId': None}, {'id': 'owned', 'kind': 'owned_product', 'value': 'My desk lamp', 'productId': 'lamp'}],
             'edges': [{'source': 'size', 'target': 'owned', 'kind': 'FITS'}]}
    preferences = '/store-api/intelligence/preferences'
    first.choose({})
    shop.call(preferences, h=first.h, expected=403)
    first.choose({'personalization': True})
    shop.call(preferences, {'graph': graph, 'revision': 0, 'useForAdvice': False}, first.h, 'PUT')
    assert shop.call(preferences, h=first.h)['graph'] == graph
    shop.call(preferences, {'graph': graph, 'revision': 0}, first.h, 'PUT', 409)
    assert shop.call(preferences, h=second.h)['revision'] == 0
    shop.call(preferences, h={**first.h, 'x-tenant': 'workshop'}, expected=404)
    passed('consent-required typed private graph, native context isolation, export and revision fencing')

    for event in ('intelligence.experiment.changed', 'intelligence.experiment.result'):
        flow = {'name': {'en-GB': 'Synthetic intelligence notification'}, 'active': True, 'event': event, 'condition': {'type': 'alwaysValid'},
                'action': 'note', 'instruction': {'en-GB': 'An intelligence event was processed.'}, 'locale': 'en-GB'}
        shop.call('/api/automation/flows/' + event.replace('.', '_'), {'revision': 0, 'data': flow}, shop.h, 'PUT')
    shop.call('/api/intelligence/experiment.create', {'design': DESIGN, 'approve': True}, expected=401)
    shop.intelligence('experiment.create', {'design': {**DESIGN, 'automation': {'finish': True, 'apply': True}}, 'approve': True}, 400)
    for arms in ({'treatment': 'price:900'}, {'control': 'offer:a', 'treatment': 'offer:b'}, {'treatment': 'discovery'}):
        shop.intelligence('experiment.create', {'design': {**DESIGN, **arms}, 'approve': True}, 400)
    measured = created(shop)
    started(shop, measured)
    for visitor in (first, second):
        shown = visitor.experience()
        assert shown['experimentId'] == measured and shown['propensity'] == 0.5 and shown['arm'] in (0, 1), shown
        assert visitor.experience() == shown
    report = shop.report(measured)
    assert sum(report['unitsPerArm']) == 2 and report['interval95'] is None and report['phase'] == 'running' and 'outcome' not in {k for k, v in report.items() if v}, report
    shop.intelligence('experiment.finish', {'id': measured, 'revision': 2, 'approve': True}, 409)
    # Neither the simulated card nor a capture that is not live counts in a live shop.
    first.orders(shop.product, SIMULATED)
    shop.paid([second])
    assert shop.report(measured)['netCollectedMinor'] == '0'
    shop.refund([second], 500)
    shop.confirmed_live()
    paid = int(shop.sql("SELECT amount_minor FROM payment_attempts WHERE tenant=:'shop' AND order_id=:'placed';", placed=second.order))
    assert shop.report(measured)['netCollectedMinor'] == str(paid - 500)
    passed('the assignment is random, kept and shown by the storefront; only a confirmed live capture minus its refund counts')

    first.choose({})
    shop.call(preferences, h=first.h, expected=403)
    assert shop.sql("SELECT count(*) FROM private_preferences WHERE tenant=:'shop';") == '0'
    report = shop.report(measured)
    assert report['withdrawals'] == 1 and sum(report['unitsPerArm']) == 1, report
    shop.later(measured, SETTLED)
    shop.intelligence('experiment.finish', {'id': measured, 'revision': 2, 'approve': True})
    ended = shop.report(measured)
    assert ended['outcome'] == {'result': 'notProvable', 'reason': 'consentWithdrawn'} and ended['interval95'] is None, ended
    shop.call('/api/intelligence/experiment.report', {'id': measured}, {**shop.h, 'x-tenant': 'atelier'}, expected=403)
    # A merchant of another shop does not find the experiment there either.
    foreign = {'x-tenant': 'atelier', 'Authorization': 'Bearer ' + os.environ['MERCHANT_TOKEN']}
    shop.call('/api/intelligence/experiment.report', {'id': measured}, foreign, expected=400)
    shop.intelligence('experiment.publish', {'id': measured, 'revision': row(shop, measured)['revision'], 'approve': True}, 400)
    passed('a withdrawn consent erases the private graph and the assignment and leaves nothing provable; another shop reads nothing')

    # A run that ends by itself with too few visitors is undecided, and the next suggestion plans a larger and longer one.
    small = created(shop, automation={'finish': True, 'apply': False})
    started(shop, small)
    second = Visitor(shop, {'personalization': True})
    assert second.experience()['experimentId'] == small
    shop.later(small, SETTLED)
    kept = decision(shop, small, 'kept')
    assert row(shop, small)['state'] == 'completed' and kept['outcome'] == {'result': 'notProvable', 'reason': 'tooFewUnits'}, kept
    assert kept['decidedBy'] == WORKER and shop.report(small) == kept
    assert shop.sql("SELECT count(*) FROM knowledge_relations WHERE tenant=:'shop' AND kind='EXPERIMENT_RESULT' AND source_id=:'id' AND state='evidenced';", id=small) == '1'
    assert shop.sql("SELECT count(*) FROM outbox WHERE tenant=:'shop' AND kind='intelligence.experiment.result' AND data->>'id'=:'id';", id=small) == '1'
    advice = shop.intelligence('experiment.suggest')
    assert advice['fit'] == 'notLayout' and advice['design'] is None and [s for s in advice['signals'] if s['count']] == [
        {'kind': 'returns', 'count': 1, 'base': 1, 'days': 30, 'layout': False}], advice
    shop.closes(shop.visitors(2))
    together(lambda v: v.looks_at(shop.product), shop.visitors(3, analytics=True))
    advice = shop.intelligence('experiment.suggest')
    assert {'kind': 'failedCheckouts', 'count': 2, 'base': 3, 'days': 30, 'layout': False} in advice['signals'], advice
    assert advice['fit'] == 'tooFewVisitors' and advice['design'] is None, advice
    assert advice['signals'][0] == {'kind': 'viewsWithoutCart', 'count': 3, 'base': 3, 'days': 30, 'layout': True}, advice
    assert advice['earlier']['experimentId'] == small and advice['earlier']['reason'] == 'tooFewUnits', advice
    assert advice['plan']['minimumPerArm'] == 200 and advice['plan']['durationHours'] > DESIGN['durationHours'] and advice['saved'] is False, advice
    passed('an undecided run is read out once, stays in the shop memory and makes the next suggestion larger and longer')


def from_a_sentence(shop, model):
    """The merchant writes a sentence; the server keeps the structured goal after the review."""
    operation = {'name': 'knowledge.goal.create', 'label': 'More paid orders', 'arguments_json': json.dumps(
        {'goal': {'title': 'More paid orders, but never more than a fifth refunded', 'measure': 'paidOrders',
                  'limits': {'refundRateMaxBps': 2000, 'minimumOrders': 5}, 'budget': {'totalMinor': 1_000_000, 'stepMinor': 1_000_000}, 'deadline': day(60)}})}
    run, preview = shop.proposal(model, {'operations': [operation]},
                                 'I want more paid orders by the end of the quarter, never more than 20 percent refunds, and I risk 10,000 euros')
    assert 'the merchant approves the step and not the summary' in model.told and f'Today is {day(0)}' in model.told, 'the planner says how a sentence becomes a goal'
    reviewed = json.loads(preview['proposal']['operations'][0]['arguments_json'])['goal']
    assert reviewed['channel'] == 'default' and reviewed['watchDays'] == 7 and reviewed['budget']['currency'] == 'EUR', reviewed
    assert not goals(shop), 'nothing is saved before the merchant approves'
    shop.approve(run)
    stored = until(lambda: goals(shop), 'the approved goal is saved')
    assert len(stored) == 1, stored
    (goal_id, kept), = stored.items()
    assert kept['goal'] == reviewed and kept['budget']['usable'] and reserved(shop, goal_id) == 0, kept
    passed('one sentence in the AI workspace becomes a reviewed, structured goal with its budget in the kernel')
    return goal_id


def broken_limit(shop, server, goal_id):
    """Refunds in the tested arm break the limit; the server is killed in the middle of the run."""
    before = shop.mode()
    experiment = created(shop, goal_id, automation={'finish': True, 'apply': True})
    started(shop, experiment)
    assert reserved(shop, goal_id) == 1_000_000
    shop.intelligence('experiment.start', {'id': experiment, 'revision': 1, 'approve': True}, 409)
    assert reserved(shop, goal_id) == 1_000_000, 'a repeated start reserves nothing'
    control, tested = shop.assigned(9)
    shop.paid(control[:7] + tested[:8])
    shop.refund(control[:1], 500)
    server.killed()
    for visitor, arm in ((control[0], 0), (tested[0], 1), (control[-1], 0), (tested[-1], 1)):
        visitor.experience()
        # A visitor who ordered has no open cart any more and sees the shop's own layout.
        assert visitor.arm == (None if visitor.order else arm), 'a restart keeps every assignment'
    shop.refund(tested[:4])
    shop.confirmed_live()
    until(lambda: row(shop, experiment)['state'] == 'stopped', lambda: shop.report(experiment), 120)
    report = shop.report(experiment)
    check = report['course']['stopped']['check']
    assert check['limit'] == 'refundRate' and check['broken'] and check['observed'] == 5000 and check['base'] == 8, check
    assert report['outcome'] == {'result': 'takenBack', 'reason': 'limitBroken'} and report['stoppedEarly'] and report['interval95'] is None, report
    controls, treated = report['groups']
    assert (controls['paidOrders'], treated['paidOrders']) == (7, 8) and controls['refundedMinor'] == 500 and treated['refundedMinor'] * 2 == treated['capturedMinor'], report['groups']
    for visitor in shop.come(shop.visitors(4, personalization=True)) + shop.come([tested[-1]]):
        shown = visitor.experience()
        assert shown['variant'] == 'discovery' and shown['propensity'] == 1 and shown['arm'] == 0 and shown['experimentId'] == experiment, shown
    assert shop.mode() == before
    actors = shop.sql("SELECT data->>'actor' FROM outbox WHERE tenant=:'shop' AND kind='intelligence.experiment.changed' AND data->>'id'=:'id' AND data->>'operation'='knowledge.experiment.stop';", id=experiment)
    assert actors == WORKER, actors
    together(lambda v: v.looks_at(shop.product), shop.visitors(3, analytics=True))
    advice = shop.intelligence('experiment.suggest', {'goalId': goal_id})
    assert advice['fit'] == 'answered' and advice['earlier']['experimentId'] == experiment and advice['design'] is None, advice
    assert 'goal_budget_spent' in advice['warnings'], advice
    passed('a broken refund limit stops the run by itself after a kill of the server, everyone gets the control arm, and the next suggestion knows it')


def proved(shop, experiment, buyers=(0.12, 0.7)):
    """Visitors of both arms buy and return; then the run and its settlement period are over."""
    arms = shop.assigned(100, first=216)
    chosen = [arm[:round(len(arm) * share)] for arm, share in zip(arms, buyers)]
    shop.paid(chosen[0] + chosen[1])
    shop.refund(chosen[0][:1] + chosen[1][:3])
    shop.refund(chosen[1][3:6], 500)
    running = shop.report(experiment)
    assert running['phase'] == 'running' and running['interval95'] is None and not running['causalUpliftProven'], running
    shop.later(experiment, SETTLED)
    return arms, chosen


def gain(report, arms, chosen):
    """The interval, the sample and the groups of a proved run."""
    low, high = report['interval95']
    assert report['unitsPerArm'] == [len(a) for a in arms] and 0 < low < high < 1, report
    controls, treated = report['groups']
    assert (controls['paidOrders'], treated['paidOrders']) == (len(chosen[0]), len(chosen[1])), report['groups']
    assert controls['refundedMinor'] > 0 and treated['refundedMinor'] > controls['refundedMinor'], report['groups']
    assert int(report['netCollectedMinor']) == sum(g['capturedMinor'] - g['refundedMinor'] for g in report['groups']), report
    assert {'independentVisitors', 'recordedRefundsOnly', 'cappedAmounts'} <= set(report['assumptions']), report
    assert report['conditions']['channel'] == 'default' and report['conditions']['minimumPerArm'] == 100, report


def not_affordable(shop):
    """A proved gain whose publication is the step above the budget: nothing is published and nothing more is reserved."""
    goal_id = stated(shop, goal('One step only', 10_000, 10_000))
    before = shop.mode()
    experiment = created(shop, goal_id, automation={'finish': True, 'apply': True})
    started(shop, experiment)
    arms, chosen = proved(shop, experiment)
    report = decision(shop, experiment, 'refused')
    gain(report, arms, chosen)
    assert report['course']['refused']['reason'] == 'budget' and 'published' not in report['course'], report['course']
    assert report['outcome'] == {'result': 'improved', 'reason': 'proved'} and shop.mode() == before, report
    shop.intelligence('experiment.publish', {'id': experiment, 'revision': row(shop, experiment)['revision'], 'approve': True}, 403)
    assert shop.mode() == before and reserved(shop, goal_id) == 10_000
    passed('a proved gain is not published when the budget does not cover that step, neither by the worker nor by a person')


def published_and_restored(shop, server):
    """One approval: the worker proves, publishes, watches and takes back; the third step of a budget for two does not start."""
    goal_id = stated(shop, goal('More revenue per visitor', 20_000, 10_000))
    before = shop.mode()
    experiment = created(shop, goal_id, automation={'finish': True, 'apply': True})
    started(shop, experiment)
    arms, chosen = proved(shop, experiment)
    report = decision(shop, experiment, 'published')
    gain(report, arms, chosen)
    assert report['phase'] == 'watching' and not report['outcome'], report
    course = report['course']['published']
    assert (course['before'], course['after'], course['actor']) == (before, 'comparison', WORKER) and shop.mode() == 'comparison', course
    assert reserved(shop, goal_id) == 20_000
    passed(f"the worker proves a gain from {report['unitsPerArm']} visitors with orders and refunds in both arms, publishes it once and keeps the state before")

    following = created(shop, goal_id)
    refused = started(shop, following, 403)
    assert row(shop, following)['state'] == 'draft' and reserved(shop, goal_id) == 20_000 and not goals(shop)[goal_id]['budget']['usable'], refused
    assert shop.intelligence('experiment.suggest', {'goalId': goal_id})['design'] is None
    passed('the next step above the budget does not start and reserves nothing')

    buyers = shop.paid(shop.visitors(8))
    shop.refund(buyers[:3])
    server.killed()
    shop.confirmed_live()
    ended = decision(shop, experiment, 'restored')
    watched = ended['course']['watched']
    assert watched['restored'] and not watched['changedSince'] and watched['check']['limit'] == 'refundRate' and watched['check']['base'] == 8, watched
    assert ended['outcome'] == {'result': 'takenBack', 'reason': 'limitBrokenAfterPublication'} and shop.mode() == before, ended
    together(lambda v: v.looks_at(shop.product), shop.visitors(3, analytics=True))
    advice = shop.intelligence('experiment.suggest', {'goalId': goal_id})
    assert advice['fit'] == 'answered' and advice['earlier']['experimentId'] == experiment and advice['earlier']['result'] == 'takenBack', advice
    known = json.loads(shop.sql("SELECT data FROM knowledge_relations WHERE tenant=:'shop' AND kind='EXPERIMENT_RESULT' AND source_id=:'id';", id=experiment))
    assert known['outcome'] == ended['outcome'] and known['conditions'] == ended['conditions'], known
    found = shop.call('/api/knowledge/domains/search', {'domain': 'experience', 'query': 'layout experiment taken back discovery comparison'}, shop.h)
    assert any(experiment in json.dumps(source) for source in found['sources']), found['sources']
    passed('refunds after the publication break the limit; after another kill the worker restores the layout, and the shop remembers why')


def simulated(shop, model):
    """The same gain in a private sandbox, where a synthetic customer also fails."""
    stage = shop.sandbox('Simulated visitors')
    group = key()
    model.scenario = {'action': 'merchant.product.save', 'productId': shop.product, 'quantity': 1, 'query': '', 'reason': 'Synthetic'}
    stage.call('/api/agent/scenarios', {'requestId': group, 'title': 'One purchase', 'instruction': 'Buy one piece.', 'inference': {'provider': 'openai'},
        'profiles': [{'id': 'budget', 'name': 'Budget shopper', 'goal': 'Buy one piece', 'budgetMinor': 100000, 'locale': 'en-GB', 'country': 'DE'}]}, stage.h)
    until(lambda: stage.call('/api/agent/scenarios/' + group, h=stage.h)['runs'][0]['state'] == 'failed', 'the synthetic customer fails', 90)
    failed = {'kind': 'failedScenarioRuns', 'count': 1, 'base': 1, 'days': 30, 'layout': False}
    assert failed in shop.intelligence('experiment.suggest')['signals'], shop.intelligence('experiment.suggest')
    before = stage.mode()
    goal_id = stated(stage, goal('Simulated revenue', 20_000, 10_000))
    experiment = created(stage, goal_id, automation={'finish': True, 'apply': True})
    started(stage, experiment)
    arms = stage.assigned(100, first=216)
    chosen = [arms[0][:8], arms[1][:70]]
    stage.paid(chosen[0] + chosen[1], SIMULATED)
    stage.later(experiment, SETTLED)
    report = decision(stage, experiment, 'kept')
    controls, treated = report['groups']
    assert report['simulated'] and (controls['paidOrders'], treated['paidOrders']) == (8, 70), report
    assert report['outcome'] == {'result': 'notProvable', 'reason': 'simulated'} and report['interval95'] is None and not report['causalUpliftProven'], report
    stage.intelligence('experiment.publish', {'id': experiment, 'revision': row(stage, experiment)['revision'], 'approve': True}, 409)
    assert stage.mode() == before and reserved(stage, goal_id) == 10_000 and not report['course'].get('published')
    assert shop.sql("SELECT count(*) FROM payment_attempts WHERE tenant=:'stage';", stage=stage.id) == '0'
    assert experiment not in {e['id'] for e in shop.intelligence('experiments')['experiments']}, 'the live shop does not know the simulated run'
    passed('8 against 70 simulated orders of a private sandbox are marked, prove nothing and cannot be published')


class Browser:
    """The merchant at the Studio in Chromium; the session stays between the steps."""

    def __init__(self, shop):
        self.node, self.module = browser_driver()
        self.state = tempfile.NamedTemporaryFile('w', suffix='.json', delete=False)
        self.fixture = {'base': BASE, 'shop': shop.id, 'email': shop.email, 'password': shop.password, 'state': self.state.name,
                        'screens': str(artifact_path('experiment-journey/.keep').parent)}
        self.state.close()
        self.forgets()

    def forgets(self):
        """Removes the saved session."""
        if os.path.exists(self.state.name):
            os.unlink(self.state.name)

    def step(self, name, **values):
        subprocess.run([self.node, str(ROOT / 'scripts/testing/experiment_journey.mjs'), name], cwd=ROOT, check=True, timeout=240,
                       env={**os.environ, 'BROWSER_MODULE': self.module, 'EXPERIMENT_JOURNEY': json.dumps({**self.fixture, **values})})


def journey(shop, model):
    """From the goal to the result in the browser: a person publishes, changes the layout later, and that change wins."""
    visitors = shop.visitors(230, analytics=True, personalization=True)
    together(lambda v: v.looks_at(shop.product), visitors)
    browser = Browser(shop)
    try:
        browser.step('goal', deadline=day(90))
        (goal_id, kept), = goals(shop).items()
        assert kept['goal']['limits'] == {'refundRateMaxBps': 2000, 'minimumOrders': 20} and kept['goal']['budget'] == {'totalMinor': 20_000, 'stepMinor': 10_000, 'currency': 'EUR'}, kept
        (experiment,) = shop.intelligence('experiments')['experiments']
        design, experiment = experiment['design'], experiment['id']
        assert design['durationHours'] == 720 and design['automation'] == {'finish': True, 'apply': False} and reserved(shop, goal_id) == 10_000, design
        shop.come(visitors)
        arms = [[v for v in visitors if v.arm == arm] for arm in (0, 1)]
        while min(map(len, arms)) < 100:
            for visitor in shop.come(shop.visitors(8)):
                arms[visitor.arm].append(visitor)
        chosen = [arms[0][:12], arms[1][:75]]
        shop.paid(chosen[0] + chosen[1])
        shop.refund(chosen[0][:1] + chosen[1][:3])
        shop.later(experiment, 30 + 15)
        kept = decision(shop, experiment, 'kept')
        assert kept['outcome'] == {'result': 'improved', 'reason': 'proved'} and shop.mode() == 'balanced', kept
        browser.step('result', units=kept['unitsPerArm'])
        report = shop.report(experiment)
        assert report['phase'] == 'watching' and shop.mode() == 'comparison' and reserved(shop, goal_id) == 20_000, report
        assert report['course']['published']['actor'] != WORKER, report['course']
        shop.sets_layout(model, 'discovery')
        buyers = shop.paid(shop.visitors(20))
        shop.refund(buyers[:6])
        shop.confirmed_live()
        ended = decision(shop, experiment, 'watched')
        watched = ended['course']['watched']
        assert watched['changedSince'] and not watched['restored'] and shop.mode() == 'discovery', (ended, shop.mode())
        browser.step('changed')
    finally:
        browser.forgets()
    passed('Chromium: goal, suggestion, start, result with sample and interval, publication by a person; the later manual change wins and is shown')


def events(shop):
    """Committed experiment events reach the Flow worker and the activity catalogue."""
    for event in ('intelligence.experiment.changed', 'intelligence.experiment.result'):
        flow = event.replace('.', '_')
        job = until(lambda: next((j for j in shop.call('/api/automation', h=shop.h)['jobs'] if j['flow'] == flow and j['state'] == 'completed'), None), flow)
        assert job['result']['note'] == 'An intelligence event was processed.', job
    activity = shop.call('/api/knowledge/workspace', h=shop.h)['activity']
    assert any(e['kind'] == 'intelligence.experiment.result' for e in activity)
    passed('committed experiment events reach the native Flow worker and localized knowledge activity catalogue')


def main():
    provider, model = Provider(SECRET), Model()
    server = Server(provider, model)
    only = set(filter(None, os.environ.get('EXPERIMENT_ONLY', '').split(',')))
    wanted = lambda name: not only or name in only
    try:
        shop = Shop(BASE, provider, 'goals')
        if wanted('graph'):
            private_graph(shop)
            events(shop)
        if wanted('limit'):
            broken_limit(shop, server, from_a_sentence(shop, model))
        if wanted('sandbox'):
            simulated(shop, model)
        if wanted('publish'):
            not_affordable(shop)
            published_and_restored(shop, server)
        if wanted('journey'):
            journey(Shop(BASE, provider, 'journey'), model)
        if only:
            raise SystemExit(f'Only {sorted(only)} ran; this is not the whole suite')
    finally:
        server.stop()
        provider.stop()


if __name__ == '__main__':
    main()
