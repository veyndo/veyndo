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
import uuid

from testing.experiment_shop import COMMERCE, SIMULATED, Model, Provider, Shop, Visitor, key, together, until
from testing.runtime import ROOT, artifact_path, browser_driver, serve, stop

BASE = os.environ['BASE_URL']
SECRET = 'synthetic-experiment-provider-credential'
DESIGN = {'title': 'Synthetic layout comparison', 'locale': 'en-GB', 'channel': 'default', 'control': 'discovery', 'treatment': 'comparison',
          'currency': 'EUR', 'durationHours': 24, 'settlementDays': 14, 'minimumPerArm': 100, 'outcomeCapMinor': 2000, 'cupedTheta': 0}
# A run of a day and its settlement period are over.
SETTLED = 16
WORKER = 'experiment-autopilot'
# Holds the receipt of an approved step back, so that the suite can end the server between the two writes.
HOLD = """CREATE FUNCTION hold_receipt() RETURNS trigger LANGUAGE plpgsql AS $hold$ BEGIN
    IF NEW.run_checkpoint ? 'operation-0' AND NOT coalesce(OLD.run_checkpoint,'{}'::jsonb) ? 'operation-0' THEN PERFORM pg_sleep(5); END IF;
    RETURN NEW; END $hold$;
    CREATE TRIGGER hold_receipt BEFORE UPDATE ON tasks FOR EACH ROW EXECUTE FUNCTION hold_receipt();"""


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
    # The orders of a sandbox carry the dates of its own clock, the experiment those of the real one. Its orders count by their cart.
    known = shop.sql("SELECT pg_get_functiondef('keeps_own_time(text)'::regprocedure);")
    move = "UPDATE orders SET created_at=created_at{}interval '3 years' WHERE tenant=:'shop' AND id=:'placed';"
    shop.sql(move.format('+'), placed=second.order)
    assert shop.report(measured)['netCollectedMinor'] == '0'
    shop.sql('CREATE OR REPLACE FUNCTION public.keeps_own_time(shop text) RETURNS boolean LANGUAGE sql STABLE AS $$ SELECT true $$;')
    try:
        assert shop.report(measured)['netCollectedMinor'] == str(paid - 500)
    finally:
        shop.sql(known + ';')
        shop.sql(move.format('-'), placed=second.order)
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


def broken_before_publication(shop):
    """Refunds break a limit after the run, nobody has read it out yet, and a person publishes at once."""
    goal_id = stated(shop, goal('Published by hand', 20_000, 10_000))
    before = shop.mode()
    experiment = created(shop, goal_id)
    started(shop, experiment)
    _, chosen = proved(shop, experiment)
    shop.intelligence('experiment.finish', {'id': experiment, 'revision': row(shop, experiment)['revision'], 'approve': True})
    shop.refund(chosen[1][6:28])
    shop.confirmed_live()
    shop.intelligence('experiment.publish', {'id': experiment, 'revision': row(shop, experiment)['revision'], 'approve': True}, 409)
    report = shop.report(experiment)
    assert 'published' not in report['course'] and report['course']['stopped']['check']['limit'] == 'refundRate', report['course']
    assert report['outcome'] == {'result': 'takenBack', 'reason': 'limitBroken'} and shop.mode() == before, report
    assert reserved(shop, goal_id) == 10_000
    passed('a person cannot publish a run whose limit broke, although nobody had read it out before')


def published_and_restored(shop, server, model):
    """One approval: the worker proves, publishes, watches and takes back; the third step of a budget for two does not start."""
    goal_id = stated(shop, goal('More revenue per visitor', 20_000, 10_000))
    shop.sets_layout(model, 'discovery')
    before = shop.mode()
    known = Visitor(shop, {'personalization': True})
    assert known.experience()['variant'] == 'discovery'
    experiment = created(shop, goal_id, automation={'finish': True, 'apply': True})
    started(shop, experiment)
    arms, chosen = proved(shop, experiment)
    report = decision(shop, experiment, 'published')
    gain(report, arms, chosen)
    assert report['phase'] == 'watching' and not report['outcome'], report
    course = report['course']['published']
    assert (course['before'], course['after'], course['actor']) == (before, 'comparison', WORKER) and shop.mode() == 'comparison', course
    newer = Visitor(shop, {'personalization': True})
    assert [v.experience()['variant'] for v in (known, newer)] == ['comparison'] * 2, 'the published layout reaches a visitor who knew the shop'
    assert reserved(shop, goal_id) == 20_000
    passed(f"the worker proves a gain from {report['unitsPerArm']} visitors with orders and refunds in both arms, publishes it once and keeps the state before")

    following = created(shop, goal_id, control='comparison', treatment='discovery')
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
    assert [v.experience()['variant'] for v in (known, newer)] == ['discovery'] * 2, 'the restored layout reaches everybody who saw the published one'
    together(lambda v: v.looks_at(shop.product), shop.visitors(3, analytics=True))
    advice = shop.intelligence('experiment.suggest', {'goalId': goal_id})
    assert advice['fit'] == 'answered' and advice['earlier']['experimentId'] == experiment and advice['earlier']['result'] == 'takenBack', advice
    known = json.loads(shop.sql("SELECT data FROM knowledge_relations WHERE tenant=:'shop' AND kind='EXPERIMENT_RESULT' AND source_id=:'id';", id=experiment))
    assert known['outcome'] == ended['outcome'] and known['conditions'] == ended['conditions'], known
    found = shop.call('/api/knowledge/domains/search', {'domain': 'experience', 'query': 'layout experiment taken back discovery comparison'}, shop.h)
    assert any(experiment in json.dumps(source) for source in found['sources']), found['sources']
    passed('refunds after the publication break the limit; after another kill the worker restores the layout, and the shop remembers why')


def limits_first(shop, neighbour, model):
    """Partial refunds take the margin below its limit while both agent lanes wait for a model and 200 other experiments are due."""
    settings = shop.call(COMMERCE, h=shop.h)
    settings['data']['aiPolicy']['corridors'] = [{'productId': shop.product, 'currency': 'EUR', 'minimumMinor': 100, 'maximumMinor': 100_000, 'unitCostNetMinor': 1500}]
    shop.call(COMMERCE, {'data': settings['data'], 'revision': settings['revision']}, shop.h, 'PUT')
    goal_id = stated(shop, goal('Keep the margin', 100_000, 50_000, limits={'marginMinBps': 2000, 'minimumOrders': 5}))
    experiment = created(shop, goal_id)
    started(shop, experiment)
    control, tested = shop.assigned(6)
    shop.paid(control[:5] + tested[:5])
    shop.confirmed_live()
    checks = shop.report(experiment)['checks']
    assert [(c['limit'], c['judged'], c['broken']) for c in checks] == [('margin', True, False), ('budget', True, False)], checks
    shop.sql("""INSERT INTO intelligence_experiments(tenant,id,channel,data,state,actor,goal_id,created_at,started_at,ends_at)
        SELECT tenant,'00000000-0000-0000-0000-'||lpad(n::text,12,'0'),channel,data,'completed',actor,goal_id,now()-interval '3 days',now()-interval '2 days',now()-interval '1 day'
        FROM intelligence_experiments,generate_series(1,200) n WHERE tenant=:'shop' AND id=:'experiment';""", experiment=experiment)
    model.free.clear()
    try:
        # A shop has one ordinary run at a time, so two shops fill the two lanes.
        runs = [(asking, asking.asks('A question')) for asking in (shop, neighbour)]
        until(lambda: model.waiting == 2, 'both agent lanes wait for the model')
        shop.refund(tested[:5], 500)
        shop.confirmed_live()
        until(lambda: row(shop, experiment)['state'] == 'stopped', 'the limit is judged beside the agent runs and the other experiments', 75)
        assert {asking.call(f'/api/agent/runs/{run}', h=asking.h)['state'] for asking, run in runs} == {'running'}
    finally:
        model.free.set()
    check = shop.report(experiment)['course']['stopped']['check']
    # 20.00 of 25.00 euros are left of every order: 16.81 net for goods that cost 15.00.
    assert check['limit'] == 'margin' and check['base'] == 5 and 1050 < check['observed'] < 1100, check
    passed('partial refunds lower the margin, and its limit stops the run although both agent lanes are busy and 200 other experiments are due')


def finished_with_its_event(shop):
    """A run ends together with the event that tells so: while the event cannot be written, the run stays open."""
    ended = "kind='intelligence.experiment.changed' AND data->>'operation'='knowledge.experiment.finish'"
    experiment = created(shop, automation={'finish': True, 'apply': False})
    started(shop, experiment)
    shop.sql("""CREATE SEQUENCE refused_events;
        CREATE FUNCTION refuse_event() RETURNS trigger LANGUAGE plpgsql AS $refuse$ BEGIN
            PERFORM nextval('refused_events'); RAISE EXCEPTION 'no event'; END $refuse$;
        CREATE TRIGGER refuse_event BEFORE INSERT ON outbox FOR EACH ROW
            WHEN (NEW.kind='intelligence.experiment.changed' AND NEW.data->>'operation'='knowledge.experiment.finish') EXECUTE FUNCTION refuse_event();
        UPDATE intelligence_experiments SET started_at=now()-interval '2 days',ends_at=now()-interval '1 day' WHERE tenant=:'shop' AND id=:'experiment';""", experiment=experiment)
    try:
        until(lambda: shop.sql('SELECT is_called FROM refused_events;') == 't', 'the worker ends the run', 60)
        assert row(shop, experiment)['state'] == 'running'
    finally:
        shop.sql('DROP TRIGGER refuse_event ON outbox; DROP FUNCTION refuse_event(); DROP SEQUENCE refused_events;')
    until(lambda: row(shop, experiment)['state'] == 'completed', 'the next round ends it', 60)
    assert shop.sql(f"SELECT count(*) FROM outbox WHERE tenant=:'shop' AND {ended} AND data->>'id'=:'experiment';", experiment=experiment) == '1'
    passed('the worker ends a run together with its event, or not at all')


def another_layout(shop, model):
    """A goal compares the shop's layout with another one, never with itself."""
    goal_id = stated(shop, goal('Another layout', 20_000, 10_000))
    early = created(shop, goal_id)
    shop.sets_layout(model, 'comparison')
    started(shop, early, 409)
    shop.intelligence('experiment.create', {'design': DESIGN, 'goalId': goal_id, 'approve': True}, 409)
    assert reserved(shop, goal_id) == 0
    turned = created(shop, goal_id, control='comparison', treatment='discovery')
    started(shop, turned)
    shop.intelligence('experiment.stop', {'id': turned, 'revision': row(shop, turned)['revision'], 'approve': True})
    passed('a goal does not test the layout the shop shows already, also when that changed after the registration')


def budgets_of(shop):
    """The mandates of all goals with the sum of their ceilings."""
    return shop.sql("SELECT count(*)||'|'||coalesce(sum(budget_ceiling_minor),0)||'|'||count(*) FILTER(WHERE active) FROM kernel_mandates WHERE tenant=:'shop' AND id LIKE 'goal:%';")


def stated_once(shop, server, model):
    """A repeated request and a step that runs twice after a crash state one goal with one budget."""
    body = {'id': str(uuid.uuid4()), 'goal': goal('Stated once', 20_000, 10_000), 'approve': True}
    answers = together(lambda _: shop.intelligence('goal.create', body), range(4))
    assert {a['id'] for a in answers} == {body['id']} and list(goals(shop)) == [body['id']] and budgets_of(shop) == '1|20000|1', answers
    shop.intelligence('goal.create', {**body, 'goal': goal('Another one', 30_000, 10_000)}, 409)
    shop.intelligence('goal.create', {**body, 'id': 'goal-1'}, 400)
    shop.intelligence('goal.close', {'id': body['id'], 'revision': 1, 'approve': True})
    shop.intelligence('goal.create', body)
    assert goals(shop)[body['id']]['state'] == 'closed' and budgets_of(shop) == '1|20000|0', 'a repeated request opens no closed goal'

    operation = {'name': 'knowledge.goal.create', 'label': 'Goal', 'arguments_json': json.dumps({'goal': goal('Approved once', 40_000, 10_000)})}
    run, _ = shop.proposal(model, {'operations': [operation]}, 'More revenue')
    shop.sql(HOLD)
    try:
        shop.approve(run)
        until(lambda: len(goals(shop)) == 2, 'the approved goal is saved')
        assert shop.sql("SELECT run_checkpoint ? 'operation-0' FROM tasks WHERE tenant=:'shop' AND id=:'run';", run=run) == 'f', 'its receipt is not'
        server.killed()
    finally:
        shop.sql('DROP TRIGGER hold_receipt ON tasks; DROP FUNCTION hold_receipt();')
    shop.sql("UPDATE tasks SET run_until=now()-interval '1 second' WHERE tenant=:'shop' AND id=:'run';", run=run)
    state = lambda *wanted: until(lambda: (s := shop.call(f'/api/agent/runs/{run}', h=shop.h))['state'] in wanted and s, wanted)
    stopped = state('uncertain')
    shop.call(f'/api/agent/runs/{run}/resume', {'revision': stopped['revision'], 'approve': True}, shop.h)
    state('ready')
    assert len(goals(shop)) == 2 and budgets_of(shop) == '2|60000|1', goals(shop)
    passed('a repeated request, four at once and an approved step continued after a kill of the server state one goal with one budget')


def mandates(shop):
    """What the person who starts an experiment may do and risk holds for the goal as well."""
    eis = COMMERCE + '/eis'
    colleague = shop.member('approver')
    owner, other = (shop.call(eis + '/action-space', h=h)['actor'] for h in (shop.h, colleague))
    people = [{'id': one, 'partyRef': one, 'displayKind': 'person', 'active': True} for one in (owner, other)]

    def grants(holder, id, **fields):
        shop.call(eis + '/setup', {'principals': people, 'mandates': [{'id': id, 'principalId': holder, 'role': 'operator', 'active': True, **fields}]}, shop.h)

    draft = created(shop)
    grants(owner, 'quotes-only', allowedActions=['request_quote'])
    shop.intelligence('goal.create', {'goal': goal('Not permitted', 20_000, 10_000), 'approve': True}, 403)
    started(shop, draft, 403)
    assert row(shop, draft)['state'] == 'draft' and budgets_of(shop) == '0|0|0'
    passed('a person whose mandate does not name experiments starts none, with a goal or without')

    grants(owner, 'experiments', allowedActions=['*'], budgetCeilingMinor=15_000, budgetUnit='EUR', approvalThresholdMinor=5_000)
    grants(other, 'approver', allowedActions=['*'])
    first, second = (stated(shop, goal(title, 20_000, 10_000)) for title in ('First', 'Second'))
    experiment = created(shop, first)
    start = {'id': experiment, 'revision': 1, 'approve': True}
    wanted = shop.intelligence('experiment.start', start, 403)['errors'][0]['approval']
    assert (wanted['verb'], wanted['amountMinor'], wanted['unit'], wanted['subject']) == ('start_experiment', 10_000, 'EUR', f'experiment:{experiment}'), wanted
    named = {'mandateId': wanted['mandateId'], 'approvalDigest': wanted['approvalDigest']}
    approve = {'verb': 'approve_mandate_action', 'args': named}
    alone = shop.call(eis + '/execute', approve, {**shop.h, 'Idempotency-Key': key()}, expected=403)['errors'][0]
    assert 'another person has to approve' in alone['detail'], alone
    shop.call(eis + '/execute', approve, {**colleague, 'Idempotency-Key': key()})
    assert row(shop, experiment)['state'] == 'draft' and reserved(shop, first) == 0
    shop.intelligence('experiment.start', {**start, 'approvalDigest': wanted['approvalDigest']})
    assert reserved(shop, first) == 10_000
    shop.intelligence('experiment.stop', {'id': experiment, 'revision': 2, 'approve': True})
    refused = started(shop, created(shop, second), 403)['errors'][0]
    assert 'budget ceiling exceeded' in refused['detail'] and reserved(shop, second) == 0, refused
    passed('a goal stays within the mandate of the person who gave it: its threshold asks another person, and two goals share its ceiling')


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
        if wanted('rules'):
            mandates(Shop(BASE, provider, 'mandates'))
            stated_once(Shop(BASE, provider, 'once'), server, model)
            finished_with_its_event(Shop(BASE, provider, 'finish'))
            neighbour = Shop(BASE, provider, 'layouts')
            another_layout(neighbour, model)
            limits_first(Shop(BASE, provider, 'margin'), neighbour, model)
        if wanted('sandbox'):
            simulated(shop, model)
        if wanted('publish'):
            not_affordable(shop)
            broken_before_publication(shop)
            published_and_restored(shop, server, model)
        if wanted('journey'):
            journey(Shop(BASE, provider, 'journey'), model)
        if only:
            raise SystemExit(f'Only {sorted(only)} ran; this is not the whole suite')
    finally:
        server.stop()
        provider.stop()


if __name__ == '__main__':
    main()
