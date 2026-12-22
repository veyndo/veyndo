"""Programs for the hook compiler: random carts for the comparison with plain JavaScript, and what the language refuses."""
import json
import random
import subprocess

from .runtime import ROOT

KINDS = ['price', 'discount', 'shipping', 'validation']
TEXT = lambda en, de, fr, es: {'en': en, 'de': de, 'fr': fr, 'es': es}
RULES = {'name': 'rules', 'label': TEXT('Rules', 'Regeln', 'Règles', 'Reglas'), 'fields': [
    {'name': 'note', 'kind': 'string', 'label': TEXT('Note', 'Notiz', 'Note', 'Nota')},
    {'name': 'bonus', 'kind': 'integer', 'label': TEXT('Bonus', 'Bonus', 'Bonus', 'Bono')},
    {'name': 'active', 'kind': 'boolean', 'label': TEXT('Active', 'Aktiv', 'Actif', 'Activo')}]}


def carts(seed, count):
    """Frozen situations with currencies of zero and two decimals, records, unknown products and odd names."""
    rng = random.Random(seed)

    def case(n):
        currency = rng.choice([('EUR', 2), ('JPY', 0), ('EUR', 2)])
        money = lambda minor: {'minor': minor, 'currency': currency[0], 'scale': currency[1]}
        ids = rng.sample(['a', 'b', 'gift-1', 'skip-x', 'c', 'd-gift', 'long-id-äöü', 'x-stop', 'p9', 'p10'], rng.randint(0, 8))
        items = [{'id': i, 'quantity': rng.choice([1, 2, 3, 5, 12]), 'price': money(rng.choice([7, 14, 500, 499, 700, 1999, 12345, 98, 0]))} for i in ids]
        total = sum(i['quantity'] * i['price']['minor'] for i in items)
        products = [{'id': 'a', 'stock': rng.choice([0, 3, 6, 80]), 'price': money(5)}] if rng.random() < .6 else []
        fields = {'active': rng.random() < .7, 'note': rng.choice(['say "hi"\\\n', 'plain', 'größe {"bonus":1}']), 'bonus': rng.choice([5, 0, 77])}
        records = [{'entity': 'rules', 'id': 'main', 'revision': 4, 'fields': fields}] if rng.random() < .7 else []
        context = rng.choice([
            {}, {'taxStatus': 'gross', 'customerGroup': 'vip'},
            {'taxStatus': 'net', 'salesChannel': 'b2b', 'customerGroup': 'größe', 'shippingCosts': {'totalPrice': 5 if currency[1] == 0 else 4.9}},
            {'customerGroup': None, 'shippingCosts': {'unitPrice': 3, 'totalPrice': 12}, 'taxStatus': 'gross'}])
        snapshot = {'subtotal': money(rng.choice([total, 100])), 'items': items, 'products': products, 'records': records}
        return {'id': f'c{n}', 'label': {'en': 'Case'}, 'hook': rng.choice(KINDS), 'snapshot': snapshot, 'context': context}

    return [case(n) for n in range(count)]


def as_javascript(source, examples):
    """What the same program answers as plain JavaScript."""
    out = subprocess.run(['node', str(ROOT / 'scripts/hooks/oracle.mjs')], input=json.dumps({'source': source, 'examples': examples}),
                         text=True, capture_output=True, check=True).stdout
    return json.loads(out)


def rule(expression, before=''):
    """A whole program whose adjustment is one expression."""
    return f'''{before}
export function evaluate(kind: HookKind, input: HookInput): HookOutcome {{
  const {{ items, subtotal }} = cart();
  return {{ adjustment: {expression}, accepted: true, reasonCode: "x" }};
}}'''


# (name, program, part of the message its author reads)
REFUSED = [
    ('network', rule('fetch("x")'), "Cannot find name 'fetch'"),
    ('clock', rule('Date.now()'), "Cannot find name 'Date'"),
    ('process', rule('process.exit()'), "Cannot find name 'process'"),
    ('eval', rule('eval("1")'), "Cannot find name 'eval'"),
    ('import', 'import fs from "fs";\n' + rule('1'), "Cannot find module 'fs'"),
    ('nullable', rule('product("a").stock'), 'possibly'),
    ('wrong answer', 'export function evaluate() { return 1; }', 'evaluate'),
    ('number of text', rule('Number("4")'), 'Number'),
]
# Programs the compiler takes and the sandbox stops, or whose answer is no whole amount.
STOPPED = [
    ('endless loop', rule('(() => { let n = 0; while (true) { n++; } return n; })()')),
    ('endless recursion', rule('f(5)', 'function f(n: number): number { return f(n + 1); }')),
    ('fraction', rule('subtotal.minor / 3')),
]
