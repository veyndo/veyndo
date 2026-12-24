"""A model that only repeats what a shop of the handbook recorded for a request; anything else is refused, so no picture shows an invented answer."""
import json
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer


class Answers:
    """`says(words, answer)` replies to a request whose text contains all `words`; the texts of the shop are indexed with one fixed vector."""

    def __init__(self):
        self.known, self.refused = [], []
        model = self

        class Handler(BaseHTTPRequestHandler):
            def log_message(self, *_):
                pass

            def do_POST(self):
                request = json.loads(self.rfile.read(int(self.headers['Content-Length'])))
                if self.path == '/api/embed':
                    return self.reply(200, {'embeddings': [[1.0] + [0.0] * 1023 for _ in request['input']]})
                text = ' '.join(str(message.get('content', '')) for message in request.get('messages', []))
                found = next((answer for words, answer in model.known if all(word in text for word in words)), None)
                if found is None:
                    model.refused.append(text)
                    return self.reply(503, {'error': 'no recorded answer'})
                return self.reply(200, {'done': True, 'done_reason': 'stop', 'prompt_eval_count': 900, 'eval_count': 120,
                                        'message': {'role': 'assistant', 'content': json.dumps(found(request) if callable(found) else found)}})

            def reply(self, status, value):
                raw = json.dumps(value).encode()
                self.send_response(status)
                self.send_header('Content-Type', 'application/json')
                self.send_header('Content-Length', str(len(raw)))
                self.end_headers()
                self.wfile.write(raw)

        self.server = ThreadingHTTPServer(('127.0.0.1', 0), Handler)
        threading.Thread(target=self.server.serve_forever, daemon=True).start()
        self.url = f'http://127.0.0.1:{self.server.server_port}'

    def says(self, words, answer):
        self.known.append((words, answer))

    def close(self):
        self.server.shutdown()
