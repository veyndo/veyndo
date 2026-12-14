"""Pack checked reports and native workflow definitions into a network-free, operator-readable experiment."""
import argparse
import json
from pathlib import Path
import sys
sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
from testing.venture_world import ROOT, source_id, knowledge, scenario
from world import interval
from testing.venture_catalogue import fixture


def pack(folders):
    data = dict(products=[],rounds=[])
    parent = None
    for folder in folders:
        report=json.loads((folder/'report.json').read_text())
        spec=json.loads((folder/'input.json').read_text())
        note=json.loads((folder/'memory.json').read_text())
        if (note!=knowledge(report) or report['prior']!=parent or source_id(spec)!=report['graph']['input']
                or report['published'] or not report['synthetic']):
            raise ValueError('Broken experiment history')
        if not parent:
            if spec != fixture():
                raise ValueError('The illustrated furniture demo requires the reference catalogue')
            data['spec']=spec
            data['products']=[{key:row[key] for key in ('sku','label','finish','group','color','name','description')} | dict(stock=row['terms']['store']['stock'])
                              for row in spec['catalogue']]
        parent=note['evidence']
        branches=[]
        for case in report['branches']:
            app=case['app']
            quotes=case['native'][str(case['tier'])]['quotes']
            original=case['native']['10000']
            if sum(t['count'] for t in original['trials'])!=len(quotes):
                raise ValueError('Missing quote')
            branches.append({k:case[k] for k in ('app','tier','terms','training','challenger','interval','workflow','stress')} |
                            dict(manifest=original['manifest'],quotes=quotes,original=original['quotes'],
                                 source=json.loads((folder/str(case['tier'])/(app+'_000.json')).read_text())))
        # Repeat the costly-stock counterfactual to show uncertainty, even when the average leader flips.
        scarce=dict(spec,design=dict(spec['design'],procurementBps=8500))
        contributions=[[scenario(scarce,spec['models'][i],branches[i]['quotes'],seed)['metrics']['contribution']
                        for seed in spec['design']['validation']] for i in (0,2)]
        delta=[resale-sale for sale,resale in zip(*contributions,strict=True)]
        data['rounds'].append(dict(branches=branches,memory=note,design=spec['design'],comparisons=report['comparisons'],
                                   stressInterval=interval(delta),wins=sum(x>0 for x in delta)))
    template=Path(__file__).with_name('venture.html').read_text()
    logo=(ROOT/'frontend/public/brand/veyndo-logo.svg').read_text().strip()
    return template.replace('<!--BRAND-->',logo).replace('/*PAYLOAD*/',json.dumps(data,ensure_ascii=False,separators=(',',':')).replace('<',r'\u003c'))


if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('folders',type=Path,nargs='+')
    p.add_argument('--check',action='store_true')
    args=p.parse_args()
    html=pack(args.folders)
    output=ROOT/'docs/venture-demo.html'
    if args.check:
        if html!=output.read_text():
            raise SystemExit('Regenerate the reviewed demo')
    else:
        output.write_text(html)
