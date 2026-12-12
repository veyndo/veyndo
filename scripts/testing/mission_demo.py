#!/usr/bin/env python3
"""Regenerate the standalone mission lab from native worker traces."""
import argparse
import json
from commerce_missions import ROOT, execute, read


def traces():
    for key, business, budgets in (
        ('sourcing', 'trade_roast', [200, 300, 350]),
        ('furnishing', 'studio_oak', [1200, 1450, 1650]),
        ('rental', 'camera_exchange', [700, 800, 950]),
    ):
        for budget in budgets:
            for first in (['mix', 'espresso'] if key == 'sourcing' else [None]):
                mission = read(key)
                choices = None
                if first:
                    # Include a second answer only if the worker actually asks for one.
                    choices = {'initial': {'choice': first}}
                    changed = mission['tasks'][:1]
                else:
                    mission['objective'] = mission['objective'].replace(
                        '1450 EUR' if key == 'furnishing' else '800 EUR', f'{budget} EUR')
                    changed = mission['tasks']
                for task in changed:
                    for option in task['options']:
                        option['action']['limitMinor'] = budget * 100
                if first:
                    # Probe the primary path alone with the same native calculator.
                    primary = dict(mission, tasks=changed, success=[['initial']])
                    if not execute(primary, business, choices)['report']['passed']:
                        choices['alternative'] = read('choices')['alternative']
                result = execute(mission, business, choices)
                report = result['report']
                assert not any((result['database'], result['model'], report['published'], report['purchased']))
                yield dict(key=key, budget=budget, first=first, **result)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true')
    args = parser.parse_args()
    file = ROOT / 'docs/mission-demo.html'
    text = file.read_text()
    start = '<script id="traces" type="application/json">'
    head, rest = text.split(start)
    _, end = rest.split('</script>', 1)
    runs = list(traces())
    assert len({r['report']['digest'] for r in runs}) == 9
    data = json.dumps(runs, separators=(',', ':')).replace('<', r'\u003c')
    rendered = f'{head}{start}{data}</script>{end}'
    if args.check and rendered != text:
        raise SystemExit('Mission demo drift. Rebuild the host and run scripts/testing/mission_demo.py')
    if not args.check:
        file.write_text(rendered)
    print(f'PASS {len(runs)} recorded native runs across three businesses')


if __name__ == '__main__':
    main()
