#!/usr/bin/env python3
"""A view described in a sentence over HTTP: the draft the planner answers, the correction of a word the lists do not have, and the saved view that opens without a model.

The answers of the model are recorded, everything else is real. With `LIVE_VIEW_MODEL=<name>` a real local
model is asked instead and its answers to two sentences are printed; that shows those answers, not the quality of the model."""
import json
import os
import socket
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

from testing.native_tools import response as native_response
from testing.runtime import artifact_path, serve, stop

with socket.socket() as probe:
    probe.bind(('127.0.0.1', 0))
    BASE = os.environ['BASE_URL'] = f'http://127.0.0.1:{probe.getsockname()[1]}'

from saved_views import World, check, request  # noqa: E402  reads BASE_URL

SENTENCE = 'Zeig mir jeden Morgen die Mieten, die heute zurueck muessen und gefaehrdet sind, mit dem Grund und dem, was ich tun kann'
# The answer of qwen3.6:35b to this sentence, recorded with `LIVE_VIEW_MODEL`.
DESCRIBED = {'title': 'Heutige Mieten mit Risiko', 'definition': {
    'source': 'rentals', 'filter': {'due': 'today', 'risk': ['overdue', 'needed']},
    'columns': ['machine', 'order', 'state', 'from', 'due', 'risk', 'deposit', 'model'],
    'order': {'by': 'created', 'direction': 'desc'}, 'actions': ['handover', 'return_clean', 'claim_damage', 'close']}}


def planned(saved_view):
    return {'summary': 'Ein Entwurf der Ansicht liegt bereit.', 'changes': [], 'experience': None, 'expected_experience_revision': None,
            'saved_view': saved_view,
            'verdict': {'kind': 'use', 'reason': 'Gespeicherte Ansichten zeigen das.', 'entries': ['studio'], 'refusal': None, 'work': None}}


class Planner:
    """The model server of one check: it gives the prepared answers in turn and keeps what it was asked."""

    def __init__(self, *answers):
        self.answers, self.asked = list(answers), []
        planner = self

        class Wire(BaseHTTPRequestHandler):
            def log_message(self, *_):
                pass

            def do_POST(self):
                body = json.loads(self.rfile.read(int(self.headers['Content-Length'])))
                if self.path == '/api/embed':
                    return self.reply({'embeddings': [[1.0] + [0.0] * 1023 for _ in body['input']]})
                if body.get('tools'):
                    return self.reply(native_response(body, {'tool_calls': []}, 'ollama'))
                planner.asked.append(' '.join(str(message.get('content', '')) for message in body.get('messages', [])))
                answer = planner.answers.pop(0) if planner.answers else {}
                self.reply({'done': True, 'done_reason': 'stop', 'message': {'role': 'assistant', 'content': json.dumps(answer)},
                            'prompt_eval_count': 100, 'eval_count': 10})

            def reply(self, value):
                data = json.dumps(value).encode()
                self.send_response(200)
                self.send_header('Content-Type', 'application/json')
                self.send_header('Content-Length', str(len(data)))
                self.end_headers()
                self.wfile.write(data)

        self.server = ThreadingHTTPServer(('127.0.0.1', 0), Wire)
        threading.Thread(target=self.server.serve_forever, daemon=True).start()
        self.url = f'http://127.0.0.1:{self.server.server_address[1]}'

    def close(self):
        self.server.shutdown()
        self.server.server_close()


def words(planner):
    """What the planner was last told about the lists of the person."""
    return planner.asked[-1].split('Views to keep: ', 1)[1].split('\nWorkspace', 1)[0][:9000]


def ask(member, text, expected=200):
    """The proposal of the assistant; the refusal it ends with is its last message."""
    answer = request('/api/agent/chat', {'message': text, 'inference': {'provider': 'ollama'}}, {**member.headers, 'x-commerce-locale': 'de-DE'})
    last = answer['messages'][-1]
    assert ('preview' in last['data']) == (expected == 200), last
    return last['data'].get('preview') or last


def verify(world, planner):
    # The first answer names a column the list does not have; the planner is told so and corrects it once.
    wrong = json.loads(json.dumps(DESCRIBED))
    wrong['definition']['columns'] = ['machine', 'reason']
    planner.answers = [planned(wrong), planned(DESCRIBED)]
    answered = ask(world.owner, SENTENCE)
    proposal = answered['proposal']
    assert proposal['saved_view'] == DESCRIBED, proposal
    assert len(planner.asked) == 2 and 'column reason' in planner.asked[1], planner.asked[1][-1500:]
    assert answered['verdict']['nextStep'] == {'kind': 'open', 'view': 'savedViews'}, answered['verdict']
    told = words(planner)
    assert 'rentals: things lent' in told and 'return_clean' in told and world.model in told, told[:3000]
    # Nothing is stored by describing it. The person saves the draft, and opening it asks no model.
    assert world.owner.names(mine=False) == set()
    world.owner.save('due_today', proposal['saved_view']['definition'], titles={'en-GB': proposal['saved_view']['title']})
    opened = world.owner.open('due_today')
    assert opened['lost'] == [] and [column['id'] for column in opened['columns']] == DESCRIBED['definition']['columns'], opened
    assert len(planner.asked) == 2, 'a view is opened without a model'
    check('A sentence becomes a draft whose every part the person may use; a wrong word is corrected once, and opening the saved view asks no model')
    # Somebody who may only read is told of no step and no payout, and an answer that names one is refused.
    world.role('writer', ['catalog.read', 'orders.read', 'knowledge.read', 'assistant.use'])
    planner.answers = [planned(DESCRIBED), planned(DESCRIBED)]
    refused = ask(world.member('writer'), SENTENCE, 400)
    assert 'action return_clean (orders.write)' in refused['content'], refused
    told = words(planner)
    assert 'rentals: things lent' in told and 'return_clean' not in told and 'splits:' not in told and 'customers:' not in told, told[:3000]
    check('The planner hears only of the lists and steps this person may use, and an answer that names another one ends as a refusal')


def live(world):
    for text in (SENTENCE, 'Show me the paid orders of the last seven days that are not shipped yet, largest first, as an entry in my menu'):
        answered = ask(world.owner, text)
        print(json.dumps({'asked': text, 'model': answered['model'], 'proposal': answered['proposal'], 'verdict': answered['verdict'],
                          'corrected': answered.get('proposalRepair')}, ensure_ascii=False, indent=1), flush=True)


if __name__ == '__main__':
    real = os.environ.get('LIVE_VIEW_MODEL')
    planner = Planner()
    env = {**os.environ, 'BIND_ADDR': BASE.removeprefix('http://'), 'PROCESS_ROLE': 'all', 'INFERENCE_ALLOW_LOOPBACK': 'true',
           'OLLAMA_URL': 'http://127.0.0.1:11434' if real else planner.url}
    if real:
        env['OLLAMA_MODEL'] = real
    with artifact_path('saved-view-sentences-server.log').open('w') as log:
        server = serve(env, BASE, log)
        try:
            world = World()
            world.rentals()
            live(world) if real else verify(world, planner)
        finally:
            stop(server)
            planner.close()
