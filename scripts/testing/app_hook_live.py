#!/usr/bin/env python3
"""Real runs of a local model that writes checkout rules. Not a registered suite: it needs Ollama, Docker and time.

    python3 scripts/testing/app_hook_live.py [--set third] [--model qwen3.6:35b] [--record]

Each brief of a set runs once in a shop of its own. The prompts were corrected after the `first` and the `second`
set, so only a set that was written down before its first run and never used for a correction measures anything. A run
counts as passed when App Studio stored a build and that build also gives the right answer for carts written here by
hand, which the model never saw. `--record` keeps the answers of the
model in fixtures/app-hooks/recorded, where `testing/app_hook_programs` replays them."""
import argparse
import copy
import json
import re
import sys
import time
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'scripts'))

from testing.app_studio_server import Model, runner, studio  # noqa: E402

RECORDED = ROOT / 'fixtures/app-hooks/recorded'


def cart(hook, lines, expected, accepted=True, group='', delivery=0):
    """One situation in cents: lines are (quantity, unit price)."""
    money = lambda minor: {'minor': minor, 'currency': 'EUR', 'scale': 2}
    items = [{'id': f'article-{n}', 'quantity': quantity, 'price': money(unit)} for n, (quantity, unit) in enumerate(lines)]
    return {'hook': hook, 'snapshot': {'subtotal': money(sum(q * u for q, u in lines)), 'items': items, 'records': [],
                                       'products': [{'id': i['id'], 'stock': 50, 'price': i['price']} for i in items]},
            'context': {'taxStatus': 'gross', 'salesChannel': 'default', 'customerGroup': group, 'shippingCosts': {'totalPrice': delivery / 100}},
            'expected': (expected, accepted)}


# The carts are the person's reading of the brief; the reason code is the model's own choice.
FIRST = {
    'line_discount': ('Wer von einem Artikel mindestens 4 Stück in den Warenkorb legt, bekommt auf diese Position 10 Prozent Rabatt.', [
        cart('discount', [(4, 1000)], 400), cart('discount', [(3, 1000), (1, 500)], 0),
        cart('discount', [(4, 200), (1, 5000)], 80), cart('discount', [(6, 1500), (10, 300)], 1200)]),
    'wholesale_minimum': ('Buyers in the customer group "wholesale" must order goods worth at least 200 EUR. Everyone else can order any amount.', [
        cart('validation', [(1, 19999)], 0, False, 'wholesale'), cart('validation', [(2, 10000)], 0, True, 'wholesale'),
        cart('validation', [(1, 500)], 0), cart('validation', [(1, 500)], 0, True, 'vip')]),
    'half_delivery': ('Halve the delivery cost from a goods value of 80 EUR.', [
        cart('shipping', [(1, 8000)], -245, delivery=490), cart('shipping', [(1, 7999)], 0, delivery=490),
        cart('shipping', [(3, 5000)], -500, delivery=1000), cart('shipping', [(1, 9000)], 0, delivery=0)]),
}
SECOND = {
    'bulk_euro': ('Each article of which a customer buys 10 or more pieces gets 1 EUR off per piece.', [
        cart('discount', [(10, 500)], 1000), cart('discount', [(9, 500)], 0),
        cart('discount', [(12, 800), (2, 3000)], 1200), cart('discount', [(10, 500), (11, 700)], 2100)]),
    'twenty_pieces': ('Kein Checkout, wenn insgesamt mehr als 20 Stück im Warenkorb liegen.', [
        cart('validation', [(20, 300)], 0), cart('validation', [(21, 300)], 0, False),
        cart('validation', [(10, 300), (10, 400)], 0), cart('validation', [(11, 300), (10, 400)], 0, False)]),
    'club_delivery': ('Livraison gratuite pour le groupe de clients « club » à partir de 30 EUR d\'achat.', [
        cart('shipping', [(1, 3000)], -490, group='club', delivery=490), cart('shipping', [(1, 2999)], 0, group='club', delivery=490),
        cart('shipping', [(2, 4000)], 0, delivery=490), cart('shipping', [(2, 4000)], -1290, group='club', delivery=1290)]),
}
THIRD = {
    'small_order_fee': ('Cobra un recargo de 3 EUR en los pedidos de menos de 25 EUR.', [
        cart('price', [(1, 2499)], 300), cart('price', [(1, 2500)], 0),
        cart('price', [(2, 500)], 300), cart('price', [(3, 1000), (1, 400)], 0)]),
    'team_discount': ('Die Kundengruppe "team" bekommt 15 Prozent Rabatt auf den ganzen Warenkorb, höchstens aber 30 EUR.', [
        cart('discount', [(1, 10000)], 1500, group='team'), cart('discount', [(2, 10000)], 3000, group='team'),
        cart('discount', [(5, 10000)], 3000, group='team'), cart('discount', [(1, 10000)], 0)]),
    'five_per_article': ('Nobody may order more than 5 pieces of the same article.', [
        cart('validation', [(5, 1000)], 0), cart('validation', [(6, 1000)], 0, False),
        cart('validation', [(3, 500), (5, 700)], 0), cart('validation', [(1, 500), (6, 700)], 0, False)]),
}
SETS = {'first': FIRST, 'second': SECOND, 'third': THIRD}


class Recorder(Model):
    """Passes every request on to the real model and keeps its answers."""

    def __init__(self, upstream):
        super().__init__()
        self.upstream, self.kept = upstream, []

    def answer(self, request):
        body = json.dumps(request).encode()
        call = urllib.request.Request(self.upstream + '/api/chat', data=body, headers={'Content-Type': 'application/json'})
        with urllib.request.urlopen(call, timeout=900) as response:
            out = json.load(response)
        prompt = re.match(r'\[prompt:([^\]]+)\]', request['messages'][0]['content'])
        self.kept.append({'prompt': prompt[1] if prompt else '', 'answer': json.loads(out['message']['content'])})
        return out


def judged(api, shop, manifest, carts):
    """Runs the hand-written carts on the stored build and names every wrong answer."""
    checked = copy.deepcopy(manifest)
    declared = checked['commerceHooks']['hooks']
    missing = sorted({c['hook'] for c in carts} - set(declared))
    if missing:
        return [f'the rule has no {", ".join(missing)} hook, only {", ".join(declared)}']
    checked['capability']['examples'] = [
        {'id': f'person_{n}', 'label': {'en': 'Written by a person'}, **{k: v for k, v in c.items() if k != 'expected'},
         'expected': {'adjustment': {**c['snapshot']['subtotal'], 'minor': c['expected'][0]}, 'accepted': c['expected'][1], 'reasonCode': 'any'}}
        for n, c in enumerate(carts)]
    wrong = []
    for case, c in zip(api.call('/api/developer/examples', {'manifest': checked}, shop['headers'])['examples'], carts, strict=True):
        seen = case['observed'] and (case['observed']['adjustment']['minor'], case['observed']['accepted'])
        if seen != c['expected']:
            wrong.append(f"{case['id']}: expected {c['expected']}, got {seen or case['error']}")
    return wrong


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument('--model', default='qwen3.6:35b')
    parser.add_argument('--ollama', default='http://127.0.0.1:11434')
    parser.add_argument('--set', choices=SETS, default='third')
    parser.add_argument('--record', action='store_true')
    args = parser.parse_args()
    model, passed, briefs = Recorder(args.ollama), 0, SETS[args.set]
    with studio('app_hook_live', model.url) as (api, _), runner(api.base):
        for name, (brief, carts) in briefs.items():
            shop, started, model.kept = api.owner('live'), time.monotonic(), []
            body = {'environment': shop['stage'], 'prompt': brief, 'inference': {'provider': 'ollama', 'model': args.model}}
            try:
                out = api.call('/api/developer/briefs', body, shop['headers'], timeout=1800)
                if out['outcome'] != 'build':
                    wrong = [f"answered {out['outcome']}: {out.get('reason') or out.get('entry')}"]
                else:
                    wrong = judged(api, shop, out['manifest'], carts) if 'commerceHooks' in out['manifest'] else ['stored an app without a rule']
            except AssertionError as refused:
                wrong = [str(refused.args[0])]
            passed += not wrong
            print(f"{'PASS' if not wrong else 'FAIL'} {name}: {time.monotonic() - started:.0f} s, {len(model.kept)} model answers"
                  f" ({', '.join(k['prompt'] for k in model.kept)})" + ''.join('\n  ' + w for w in wrong), flush=True)
            if args.record:
                RECORDED.mkdir(exist_ok=True)
                kept = {'model': args.model, 'brief': brief, 'passed': not wrong, 'answers': model.kept}
                (RECORDED / f'{name}.json').write_text(json.dumps(kept, ensure_ascii=False, indent=2) + '\n')
    print(f'{passed} of {len(briefs)} real runs of {args.model} wrote a rule that also passes the hand-written carts')


if __name__ == '__main__':
    main()
