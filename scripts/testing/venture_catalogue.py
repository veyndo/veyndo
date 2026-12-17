"""Generate a deterministic synthetic catalogue, or bind an operator's explicit SKU terms to the same design."""
from pathlib import Path
import json

ROOT = Path(__file__).resolve().parents[2]
FIXTURE = ROOT/'evaluations/venture'
GROUPS = [('chair','Chair','Stuhl',320),('table','Dining table','Esstisch',1150),
          ('sofa','Sofa','Sofa',1960),('shelf','Shelving','Regal',675),('bench','Bench','Bank',480)]
FINISH = [('Oak','Eiche','#c69b6b'),('Walnut','Nussbaum','#875c45'),('Sage','Salbei','#839882'),
          ('Clay','Terrakotta','#be765b'),('Ash','Esche','#debc8d')]
SERIES = 'Alva Fjord Sora Niva Ivo Linde Onda Rune Una Emil Kato Kira Lio Sol Vale Nord Alba Noon Forma Juno'.split()


def fixture():
    design = json.loads((FIXTURE/'studio.json').read_text())
    rows = []
    for i in range(500):
        group, en, de, base = GROUPS[i % len(GROUPS)]
        finish, german, color = FINISH[(i//5) % 5]
        line = SERIES[i//25]
        price = (base + (i*37 % 97)*3)*100
        terms = {model['source']['id']:dict(priceMinor=(price*model['terms']['priceBps']+5000)//10000,
                 stock=3+(i%6), deliveryDays=4, taxBasisPoints=1900) for model in design['models']}
        rows.append(dict(id=f'atelier_{i:04d}',sku=f'AT{i:04d}',name=f'{line} {en} · {finish}',
                         description=f'{en}, {finish} finish. Collection {line}.',
                         guide='Use a damp cloth.', referenceMinor=price, group=group, color=color,
                         label=f'{line} {de}',finish=german,terms=terms))
    return dict(design, catalogue=rows)


if __name__ == '__main__':
    print(json.dumps(fixture(),ensure_ascii=False))
