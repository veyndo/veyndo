"""Rebuild the self-contained walkthrough from native business packages and three independently compiled revisions."""
import json
import subprocess
import sys
from copy import deepcopy
from pathlib import Path
from tempfile import TemporaryDirectory

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from testing.market_world import DESIGN, catalogue, design  # noqa: E402
from world import compare  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
DOC = ROOT / 'docs/business-demo.html'


def compile_case(source):
    with TemporaryDirectory() as temp:
        path = Path(temp) / 'source.json'
        path.write_text(json.dumps(source))
        result = subprocess.check_output([ROOT / 'target/debug/veyndo', '--commerce', 'package', path])
        trial = json.loads(subprocess.check_output([ROOT / 'target/debug/veyndo', '--commerce', 'trial',
                                                     path, ROOT / 'fixtures/demo-settings.json']))
    assert trial['report']['passed'] and trial['restarts'] == trial['dispatched'] == 3 * len(source['offers'])
    report = json.loads(result)
    assert report['installed'] is False
    spec = design(json.loads(DESIGN.read_text()))
    market = compare(catalogue(source, spec), spec)
    assert len(market['episodes']) == len(spec['seeds']) and not market['liveEvidence']
    return {'source': source, 'report': report, 'trial': trial, 'market': market}


def demo():
    cases = []
    for name in ['trade_roast', 'studio_oak', 'camera_exchange']:
        source = json.loads((ROOT / f'sdks/cli/examples/business/{name}.json').read_text())
        variant = deepcopy(source)
        if name == 'trade_roast':
            variant['offers'][0].update(minimum=24, increment=24, guide='Order in multiples of twenty-four.',
                                        description='Wholesale espresso. Each case holds twenty-four bags.')
            variant['processes'][0]['agentRead'] = False
        elif name == 'studio_oak':
            variant.update(orderReview='', intent='Sell tables to order with internal build and inspection records.')
            variant['offers'][0]['deliveryDays'] = 14
            variant['processes'][1]['agentRead'] = True
        else:
            variant.update(publicAgentRead=False)
            states = variant['processes'][0]['states']
            next(s for s in states if s['id'] == 'testing')['next'].remove('ready')
            next(s for s in states if s['id'] == 'testing')['next'].append('calibration')
            states.append({'id':'calibration', 'label':'Calibration', 'next':['ready','repair']})
        pair = [compile_case(source), compile_case(variant)]
        for field in ('source', 'manifest', 'business'):
            assert pair[0]['report']['lock'][field] != pair[1]['report']['lock'][field]
        cases.append(pair)
    raw = json.dumps(cases, separators=(',', ':'), ensure_ascii=False).replace('<', r'\u003c')
    html = DOC.read_text()
    start = html.index('<script id="packages" type="application/json">') + len('<script id="packages" type="application/json">')
    end = html.index('</script>', start)
    DOC.write_text(html[:start] + raw + html[end:])
    print('PASS 3 business sources and 3 revisions with distinct compiled manifests and release locks')


if __name__ == '__main__':
    demo()
