"""Recorded models for the suites about shared capabilities, behind the real wire formats of the providers.

The embedding model places a text by the concepts it names, in German, English, French and Spanish; it stands for a
multilingual model and measures none. The planner answers from the index the server disclosed, in its order: what the
shop has, then what it can install, then what another shop offers, and only then development. `calls` counts every
request by its purpose, so a suite can state that no model wrote code."""
import json
import re
import threading
import zlib
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

from testing.native_tools import response as native_response
from testing.need_development import extension

DIMENSIONS = 1024
# Words of one concept, whatever the language.
CONCEPTS = [line.split() for line in (
    'packing packstation packtisch packplatz verpacken embalaje embalar empaquetado emballage colis',
    'checklist checkliste prüfliste lista comprobación comprobar cocher vérification',
    'gift gifts geschenk geschenke geschenkbestellungen geschenkverpackung regalo regalos cadeau cadeaux',
    'note hinweis notiz aviso avisar avisa avertir prévenir melde',
    'group groups gruppe kundengruppe grupo groupe wholesale großhandel mayorista mayoristas grossiste',
    'usage nutzung verbrauch uso consumo consommation usado meter',
    'subscription abo abonnement suscripción suscripciones mensual monatlich',
    'heat wärme calor chaleur boiler heizung',
)]
CONCEPT = {word: number for number, words in enumerate(CONCEPTS) for word in words}


def meaning(text):
    """The place of a text: strong where it names a concept, faint for every other word."""
    vector = [0.0] * DIMENSIONS
    for word in re.findall(r'\w+', text.lower()):
        if word in CONCEPT:
            vector[CONCEPT[word]] = 1.0
        else:
            vector[len(CONCEPTS) + zlib.crc32(word.encode()) % (DIMENSIONS - len(CONCEPTS))] += .02
    return vector if any(vector) else [1.0] + [0.0] * (DIMENSIONS - 1)


def after(text, marker):
    """The JSON value that follows a marker in a prompt."""
    return json.JSONDecoder().raw_decode(text.split(marker, 1)[1].split('): ', 1)[1])[0]


def verdict(kind, reason, entries, work=None):
    return {'summary': reason, 'changes': [], 'experience': None, 'expected_experience_revision': None,
            'verdict': {'kind': kind, 'reason': reason, 'entries': entries, 'refusal': None, 'work': work}}


class Models:
    """The provider of one suite. `work` is what the planner has developed when nothing exists."""

    def __init__(self, work):
        self.work = work
        self.calls = []
        self.plans = []
        # What App Studio answers to a brief before anything is written.
        self.triage = {'analysis': 'Own records do this.', 'answer': 'build', 'entry': '', 'kind': 'records', 'reason': ''}
        self.triaged = []
        self.extension = extension()
        # The texts of the version have three languages; a shop that reads none of them cannot use it.
        for text in (self.extension['summary'], self.extension['manifest']['name']):
            text['es-ES'] = 'Lista de comprobación'
        for entity in self.extension['manifest']['entities']:
            for label in (entity['label'], *(field['label'] for field in entity['fields'])):
                label.pop('fr', None)
        models = self

        class Provider(BaseHTTPRequestHandler):
            def log_message(self, *args):
                pass

            def do_POST(self):
                body = json.loads(self.rfile.read(int(self.headers['Content-Length'])))
                value = models.answer(self.path, body)
                try:
                    self.send_response(200)
                    self.send_header('Content-Type', 'application/json')
                    self.end_headers()
                    self.wfile.write(json.dumps(value).encode())
                except (BrokenPipeError, ConnectionResetError):
                    pass

        self.server = ThreadingHTTPServer(('127.0.0.1', 0), Provider)
        threading.Thread(target=self.server.serve_forever, daemon=True).start()
        self.origin = f'http://127.0.0.1:{self.server.server_port}'

    def answer(self, path, body):
        if path == '/api/embed':
            texts = body['input'] if isinstance(body['input'], list) else [body['input']]
            return {'embeddings': [meaning(text) for text in texts]}
        assert path == '/v1/responses', path
        told = body['instructions']
        if told.startswith('[prompt:app-brief-triage@2]'):
            self.calls.append('triage')
            self.triaged.append(json.dumps(body['input'], ensure_ascii=False))
            return self.text(self.triage)
        if told.startswith('[prompt:app-brief@'):
            self.calls.append('code')
            return self.text(self.extension)
        assert told.startswith('[prompt:merchant-planner@8]'), told[:80]
        if body.get('tools'):
            return native_response(body, {'tool_calls': []})
        repairs = '[prompt:merchant-repair@1]' in told
        prompt = json.loads(body['input'])['originalContext'] if repairs else body['input']
        prompt = prompt if isinstance(prompt, str) else json.dumps(prompt)
        self.calls.append('repair' if repairs else 'plan')
        architecture = after(prompt, 'Software architecture knowledge (')
        directory = (architecture.get('systemIndex') or {}).get('directory') or {}
        named = [e['id'] if isinstance(e, dict) else e for kind in ('active', 'inactive') for e in directory.get(kind, [])]
        self.plans.append({'shared': architecture.get('shared') or [], 'named': named, 'prompt': prompt})
        return self.text(self.plan(named, architecture.get('shared') or []))

    def plan(self, named, shared):
        own = 'app.' + self.work['app']
        if own in named:
            return verdict('use', 'The active app keeps the checklist.', [own])
        if shared:
            return verdict('reuse', 'Another shop built and reviewed this.', [shared[0]['id']])
        return verdict('build', 'Orders carry no checklist.', ['orders'], self.work)

    @staticmethod
    def text(value):
        return {'status': 'completed', 'usage': {'input_tokens': 100, 'output_tokens': 10},
                'output': [{'type': 'message', 'content': [{'type': 'output_text', 'text': json.dumps(value)}]}]}

    def wrote_code(self):
        """Requests in which a model wrote an extension."""
        return self.calls.count('code')

    def stop(self):
        self.server.shutdown()
