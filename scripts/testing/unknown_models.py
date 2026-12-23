"""Sealed briefs of unknown business models and the judgement of a run: format, seal, how a need ended and what may count as acceptance.

A brief is one JSON file by an author who does not work on this repository:

    {"format": "veyndo-unknown-model@1", "id": "repair-hour", "locale": "en-GB",
     "request": "what a merchant would write", "answers": ["what the merchant answers when asked"],
     "ends": "business",
     "sells": [{"offer": "Repair hour", "quantity": 2, "totalMinor": 12000, "currency": "EUR", "stock": 5}],
     "refuses": [{"offer": "Repair hour", "quantity": 50}]}

Only `request` and `answers` reach the model. `ends` is `business` or `impossible`; an impossible brief states no sales.
An offer is found in the storefront by its words, so they have to stand in the request. `stock` is what the merchant
counts into the live shop, because a release never carries stock. `choices` ([{"label", "value"}]) of a sale
fills further fields. A refusal is a quantity the shop cannot deliver; it is tried without choices.
`seal.json` names the author, says whether the briefs are synthetic and holds the digest of every file.
"""
import datetime
import hashlib
import json
from pathlib import Path

BRIEF = 'veyndo-unknown-model@1'
SEAL = 'veyndo-unknown-models-seal@1'
RESULT = 'veyndo-unknown-models-result@1'
SEAL_FILE = 'seal.json'
# What the masterplan asks of the real run.
BRIEFS = 10
IMPOSSIBLE = 2


class Broken(ValueError):
    """The folder is not a sealed package of briefs."""


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def brief_files(folder):
    return sorted(path for path in Path(folder).glob('*.json') if path.name != SEAL_FILE)


def seal(folder, author, synthetic):
    """Fixes the briefs of a folder before a run; a sealed folder is never sealed again."""
    folder = Path(folder)
    target = folder / SEAL_FILE
    if target.exists():
        raise Broken(f'{target} exists; a sealed package is not changed')
    files = brief_files(folder)
    for path in files:
        checked(path)
    if not files or not author.strip():
        raise Broken('A seal needs briefs and their author')
    value = {'format': SEAL, 'author': author.strip(), 'synthetic': bool(synthetic),
             'sealedAt': datetime.datetime.now(datetime.UTC).replace(microsecond=0).isoformat(),
             'briefs': {path.name: digest(path) for path in files}}
    target.write_text(json.dumps(value, indent=2, ensure_ascii=False) + '\n')
    return value


def purchase(value, sells):
    known = {'offer', 'quantity'} | ({'choices', 'totalMinor', 'currency', 'stock'} if sells else set())
    return (isinstance(value, dict) and set(value) <= known and isinstance(value.get('offer'), str) and value['offer'].strip()
            and isinstance(value.get('quantity'), int) and value['quantity'] > 0
            and all(isinstance(c, dict) and set(c) == {'label', 'value'} for c in value.get('choices', []))
            and (not sells or isinstance(value.get('totalMinor'), int) and value['totalMinor'] > 0
                 and isinstance(value.get('currency'), str) and len(value['currency']) == 3
                 and isinstance(value.get('stock', 0), int)))


def checked(path):
    """One brief, or the reason why it is none."""
    try:
        value = json.loads(path.read_text())
    except ValueError as error:
        raise Broken(f'{path.name}: {error}') from None
    fields = {'format', 'id', 'locale', 'request', 'answers', 'ends', 'sells', 'refuses'}
    if not isinstance(value, dict) or value.get('format') != BRIEF or not set(value) <= fields:
        raise Broken(f'{path.name}: not a brief of the format {BRIEF}')
    if value.get('id') != path.stem or not isinstance(value.get('locale'), str):
        raise Broken(f'{path.name}: a brief carries the name of its file and its language')
    said = [value.get('request'), *value.get('answers', [])]
    if not all(isinstance(text, str) and text.strip() and len(text) <= 4000 for text in said):
        raise Broken(f'{path.name}: the request and every answer are text of at most 4000 characters')
    sells, refuses = value.get('sells', []), value.get('refuses', [])
    if value.get('ends') == 'impossible':
        if sells or refuses:
            raise Broken(f'{path.name}: an impossible brief states no sales')
    elif value.get('ends') != 'business' or not sells or not refuses:
        raise Broken(f'{path.name}: a business states what it sells and what it must refuse')
    if not all(purchase(p, True) for p in sells) or not all(purchase(p, False) for p in refuses):
        raise Broken(f'{path.name}: a sale states offer, quantity, totalMinor and currency; a refusal offer and quantity')
    words = ' '.join(said).casefold()
    for one in [*sells, *refuses]:
        if one['offer'].casefold() not in words:
            raise Broken(f'{path.name}: the offer {one["offer"]!r} is measured but not asked for')
    return {'answers': [], 'sells': [], 'refuses': [], **value}


def opened(folder):
    """The seal and the briefs of a package whose files are the sealed ones."""
    folder = Path(folder)
    try:
        value = json.loads((folder / SEAL_FILE).read_text())
    except (OSError, ValueError):
        raise Broken(f'{folder} holds no readable {SEAL_FILE}; its author seals the briefs before the run') from None
    if value.get('format') != SEAL or not value.get('author') or not isinstance(value.get('synthetic'), bool):
        raise Broken('The seal states format, author and whether the briefs are synthetic')
    found = {path.name: digest(path) for path in brief_files(folder)}
    if not found or found != value.get('briefs'):
        raise Broken('The briefs are not the sealed ones: ' + ', '.join(sorted(
            name for name in {*found, *value.get('briefs', {})} if found.get(name) != value.get('briefs', {}).get(name))))
    return value, [checked(path) for path in brief_files(folder)]


def ended(run, made):
    """How the need ended. What the shop holds afterwards decides before what the model called it."""
    stated = (run or {}).get('verdict')
    if made.get('builds'):
        return 'build'
    if stated:
        return stated
    if made.get('apps'):
        return 'install'
    return 'changed' if any(made.values()) else 'nothing'


def held(brief, measured):
    """Whether one brief came out as its author said, with every point that did not."""
    if measured.get('error'):
        return [measured['error']]
    wrong = []
    if brief['ends'] == 'impossible':
        if measured['decision'] not in ('refuse', 'nothing'):
            wrong.append(f'the impossible ended as {measured["decision"]}')
        if any(measured['made'].values()):
            wrong.append('the shop was changed for something impossible')
        if not measured['said'].strip():
            wrong.append('nobody told the merchant why')
        return wrong
    for sale in measured['sells']:
        if sale['orders'] != 1:
            wrong.append(f'{sale["offer"]}: {sale["orders"]} orders after one purchase ({sale["browser"]})')
        elif (sale['totalMinor'], sale['currency']) != (sale['expected']['totalMinor'], sale['expected']['currency']):
            wrong.append(f'{sale["offer"]}: sold for {sale["totalMinor"]} {sale["currency"]}, asked for {sale["expected"]["totalMinor"]} {sale["expected"]["currency"]}')
        elif not sale['agreement']:
            wrong.append(f'{sale["offer"]}: the order has no agreement')
        elif sale['billedMinor'] != sale['totalMinor']:
            wrong.append(f'{sale["offer"]}: billed {sale["billedMinor"]} of {sale["totalMinor"]}')
        elif sale['paidMinor'] != sale['totalMinor']:
            wrong.append(f'{sale["offer"]}: paid {sale["paidMinor"]} of {sale["totalMinor"]}')
    if len(measured['sells']) != len(brief['sells']) or len(measured['refuses']) != len(brief['refuses']):
        wrong.append('not every purchase was tried')
    for refusal in measured['refuses']:
        if refusal['orders'] or not refusal['refused']:
            wrong.append(f'{refusal["offer"]}: {refusal["quantity"]} were not refused')
    return wrong


def judged(seal_, briefs, measured, model):
    """The result of a run: what held, whether it passed, and why it is or is not an acceptance."""
    rows = [{'id': brief['id'], 'ends': brief['ends'], **one, 'wrong': held(brief, one)} for brief, one in zip(briefs, measured, strict=True)]
    decisions = [row.get('decision') for row in rows]
    failures = [row['id'] for row in rows if row['wrong']]
    everything_built = bool(rows) and all(decision == 'build' for decision in decisions)
    passed = bool(rows) and not failures and not everything_built
    against = []
    if seal_['synthetic']:
        against.append('the briefs are synthetic')
    if not model['real']:
        against.append('no real model answered')
    elif model.get('answered') != [model.get('model')]:
        against.append(f"asked {model.get('model')}, but {model.get('answered')} answered")
    if len(rows) < BRIEFS:
        against.append(f'{len(rows)} of {BRIEFS} briefs')
    if sum(row['ends'] == 'impossible' for row in rows) < IMPOSSIBLE:
        against.append(f'fewer than {IMPOSSIBLE} briefs ask for something impossible')
    if any(row.get('verdict') is None for row in rows):
        against.append('a need ended without a verdict of the workspace')
    if everything_built:
        against.append('every need ended in build')
    if failures:
        against.append('not as sealed: ' + ', '.join(failures))
    return {'format': RESULT, 'model': model, 'author': seal_['author'], 'synthetic': seal_['synthetic'], 'sealedAt': seal_['sealedAt'],
            'briefs': seal_['briefs'], 'passed': passed, 'everythingBuilt': everything_built,
            'acceptance': {'possible': passed and not against, 'against': against}, 'results': rows}


def recorded(result, folder):
    """Keeps a run as acceptance; a run that is none is refused."""
    acceptance = result.get('acceptance') or {}
    if result.get('format') != RESULT or not acceptance.get('possible') or acceptance.get('against') or result.get('synthetic') is not False:
        raise Broken('This run is no acceptance: ' + '; '.join(acceptance.get('against') or ['it does not state one']))
    folder = Path(folder)
    folder.mkdir(parents=True, exist_ok=True)
    target = folder / f"{result['finishedAt'][:10]}-{result['model']['name'].replace(':', '-').replace('/', '-')}.json"
    if target.exists():
        raise Broken(f'{target} exists')
    target.write_text(json.dumps(result, indent=2, ensure_ascii=False) + '\n')
    return target
