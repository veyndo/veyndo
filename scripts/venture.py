#!/usr/bin/env python3
"""Build native venture packages, independently compare them and export the experiment for review."""
import argparse
from copy import deepcopy
import json
from pathlib import Path
from testing.venture_world import run, advance
from testing.venture_catalogue import fixture
from world import interval

if __name__ == '__main__':
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('output',type=Path)
    parser.add_argument('--source',type=Path)
    parser.add_argument('--prior',type=Path,help='Previous output directory. Advance reviewed prices onto fresh market seeds.')
    args=parser.parse_args()
    spec=json.loads(args.source.read_text()) if args.source else fixture()
    prior=None
    if args.prior:
        prior=json.loads((args.prior/'report.json').read_text())
        if not args.source:
            spec=json.loads((args.prior/'input.json').read_text())
    report=run(spec,args.output,interval,prior)
    current=json.loads((args.output/'input.json').read_text())
    selected=advance(current,report)
    selected['design']=deepcopy(current['design'])
    (args.output/'selected.json').write_text(json.dumps(selected,ensure_ascii=False))
    for case in report['branches']:
        print(case['app'],case['metrics'],case['tier'],case['interval'],{k:v['metrics']['contribution'] for k,v in case['stress'].items()})
    print('Synthetic only',report['comparisons'])
