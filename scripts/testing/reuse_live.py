#!/usr/bin/env python3
"""Real runs of a local model over capabilities shops share. Not a registered suite: it needs Ollama and time.

    python3 scripts/testing/reuse_live.py [--model qwen3.6:35b] [--embedding qwen3-embedding:0.6b]

One shop offers two apps it wrote itself. Shops with other main languages describe needs in their own words, once in the
workspace chat and once as a brief for App Studio. Search, embeddings and both decisions are real; the apps and the
clean interface measurement behind their reviews are fixtures. The needs and the right answers were written down before
the first run. Two needs have no offer that meets them, so a model that always reuses fails as well; a run that ends
without a verdict is no answer to them. Every request is counted by its prompt: reuse is only right when none of them
wrote an extension."""
import argparse
import json
import re
import secrets
import sys
import threading
import time
import urllib.error
import urllib.request
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'scripts'))

from testing.reuse_shops import Installation, Shop, until  # noqa: E402

# Prompts under which a model writes an extension.
CODE = ('app-brief@', 'app-hook', 'app-generation', 'app-program')
CHECKLIST = {
    'id': 'gift_station', 'name': {'de-DE': 'Checkliste am Packtisch', 'en-GB': 'Packing checklist', 'es-ES': 'Lista de embalaje', 'fr-FR': 'Liste d’emballage'},
    'about': {'de-DE': 'Hält je Geschenkbestellung fest, welche Packschritte erledigt sind', 'en-GB': 'Records for each gift order which packing steps are done'}}
REPAIRS = {
    'id': 'repair_log', 'name': {'de-DE': 'Reparaturbuch', 'en-GB': 'Repair log', 'es-ES': 'Registro de reparaciones', 'fr-FR': 'Journal des réparations'},
    'about': {'de-DE': 'Führt je verkauftem Gerät die Reparaturen mit Befund und Datum', 'en-GB': 'Keeps the repairs of every sold device with finding and date'}}
# Language of the shop, need, and the offer that is right for it. No text of an offer is Polish.
NEEDS = [
    ('es-ES', 'Necesitamos una lista de comprobación para embalar los pedidos de regalo', 'gift_station'),
    ('fr-FR', 'Nous voulons garder une trace des réparations de chaque appareil que nous avons vendu', 'repair_log'),
    ('en-GB', 'When a customer brings a device back, we want to write down what was wrong and when it was fixed', 'repair_log'),
    ('en-GB', 'Potrzebujemy listy kontrolnej do pakowania zamówień na prezent', 'gift_station'),
    ('es-ES', 'Queremos alquilar bicicletas por horas y reservarlas en un calendario', None),
    ('en-GB', 'Send our team a note whenever an order arrives', None),
]


class Passage:
    """Passes every request on to the real models and counts it by its prompt."""

    def __init__(self, upstream):
        self.calls = []
        passage = self

        class Handler(BaseHTTPRequestHandler):
            def log_message(self, *_):
                pass

            def do_POST(self):
                raw = self.rfile.read(int(self.headers['Content-Length']))
                passage.calls.append(passage.purpose(self.path, json.loads(raw)))
                call = urllib.request.Request(upstream + self.path, data=raw, headers={'Content-Type': 'application/json'})
                try:
                    with urllib.request.urlopen(call, timeout=900) as response:
                        status, out = response.status, response.read()
                except urllib.error.HTTPError as error:
                    status, out = error.code, error.read()
                try:
                    self.send_response(status)
                    self.send_header('Content-Type', 'application/json')
                    self.end_headers()
                    self.wfile.write(out)
                except (BrokenPipeError, ConnectionResetError):
                    passage.calls[-1] += ' (given up)'

        self.server = ThreadingHTTPServer(('127.0.0.1', 0), Handler)
        threading.Thread(target=self.server.serve_forever, daemon=True).start()
        self.url = f'http://127.0.0.1:{self.server.server_port}'

    @staticmethod
    def purpose(path, body):
        if path == '/api/embed':
            return 'embedding'
        found = re.search(r'\[prompt:([^\]]+)\]', ' '.join(str(m.get('content', '')) for m in body.get('messages', [])))
        return found[1] if found else path

    def since(self, start):
        return [call for call in self.calls[start:] if call != 'embedding']


def written(about):
    """An app a person wrote: one kind of record with its form in the back office."""
    manifest = json.loads((ROOT / 'extensions/apps/product-advisor/manifest.json').read_text())
    manifest.update(id=about['id'], version='1.0.0', name=about['name'], license='MIT')
    manifest['entities'][0]['label'] = about['name']
    # Every text of the version has the four languages; what it does stands on the card in two of them.
    del manifest['presentation']['description']
    manifest['intelligence']['description'] = about['name']
    return manifest


def offered(north, about):
    build = north.imported(written(about))
    north.reviewed(build)
    card = {'title': about['name'], 'description': about['about'], 'publisher': 'Werkstatt Nord', 'license': 'MIT'}
    made = north.share('app', build['id'], build['version'], card)
    until(lambda: north.server.sql(f"SELECT index_state FROM shared_capabilities WHERE id='{made['id']}'") == 'published', 'offer is indexed')
    return made


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument('--model', default='qwen3.6:35b')
    parser.add_argument('--embedding', default='qwen3-embedding:0.6b')
    parser.add_argument('--ollama', default='http://127.0.0.1:11434')
    args = parser.parse_args()
    passage = Passage(args.ollama)
    settings = {'OLLAMA_URL': passage.url, 'INFERENCE_ALLOW_LOOPBACK': 'true', 'EMBEDDING_MODEL': args.embedding, 'OLLAMA_MODEL': args.model,
                'PLATFORM_SECRET_KEY': secrets.token_hex(32)}
    with Installation('reuse-live', settings) as server:
        server.inference, server.patience = {'provider': 'ollama', 'model': args.model}, 1800
        north = Shop(server, 'north', 'de-DE')
        offers = {about['id']: offered(north, about)['id'] for about in (CHECKLIST, REPAIRS)}
        names = {id: name for name, id in offers.items()}
        shops, right, asked = {}, 0, 0

        def judge(kind, need, expected, answer, calls, seconds, ended=True):
            nonlocal right, asked
            asked += 1
            code = [call for call in calls if call.startswith(CODE)]
            good = ended and answer == expected and not (expected and code)
            right += good
            print(f"{'PASS' if good else 'FAIL'} {kind}: {need}\n  expected {expected or 'no reuse'}, answered {answer or ('no reuse' if ended else 'nothing')};"
                  f" {seconds:.0f} s, calls: {', '.join(calls)}", flush=True)

        for locale, need, expected in NEEDS:
            shop = shops.get(locale) or shops.setdefault(locale, Shop(server, 'shop-' + locale[:2], locale))
            found = [names[entry['id']] for entry in shop.found(need)['shared']]
            print(f'  search: {found}', flush=True)
            start, began = len(passage.calls), time.monotonic()
            run = shop.ask(need)
            decided = ((run.get('preview') or {}).get('verdict') or {})
            step = decided.get('nextStep') or {}
            print(f"  run {run['state']} {run.get('error') or ''}, verdict {decided.get('kind')}: {decided.get('reason')}", flush=True)
            judge('chat', need, expected, names.get(step.get('capability')), passage.since(start), time.monotonic() - began, bool(decided.get('kind')))
            if not expected:
                continue
            start, began = len(passage.calls), time.monotonic()
            try:
                told = shop.call('/api/developer/generate', {'environment': shop.environment, 'prompt': need, 'references': [], 'inference': server.inference})
            except AssertionError as refused:
                told = {}
                print(f'  refused: {refused}', flush=True)
            entry = (told.get('entry') or {}).get('id', '')
            judge('App Studio', need, expected, names.get(entry.removeprefix('shared.')), passage.since(start), time.monotonic() - began)
        print(f'{right} of {asked} real runs of {args.model} with {args.embedding} gave the answer written down before')


if __name__ == '__main__':
    main()
