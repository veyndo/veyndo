#!/usr/bin/env python3
"""Server-emitted catalog UI documents end to end: MCP tool results, app view documents at install and delivery, Studio working views."""
from testing.app_approval import consent
import copy
import json
import os
import pathlib
import socket
import subprocess
import threading
import time
import urllib.error
import urllib.request
import uuid
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

ROOT = pathlib.Path(__file__).resolve().parents[1]
CHECKS = []
EXTENSION = 'io.modelcontextprotocol/ui'
MIME = 'text/html;profile=mcp-app'
ANNOUNCE = {'io.modelcontextprotocol/clientCapabilities': {'extensions': {EXTENSION: {'mimeTypes': [MIME]}}}}
CATALOG = 'veyndo:components/1'
WORKSPACE = 'veyndo:studio-workspace-v1'


def passed(name):
    CHECKS.append(name)
    print('PASS', name, flush=True)


def free_port():
    with socket.socket() as s:
        s.bind(('127.0.0.1', 0))
        return s.getsockname()[1]


# The Studio model fixture proposes one working view and tries to smuggle its own document past admission.
INJECTED = [{'version': '1.0', 'createSurface': {'surfaceId': 'x', 'catalogId': WORKSPACE}},
            {'version': '1.0', 'updateComponents': {'surfaceId': 'x', 'components': [
                {'id': 'root', 'component': 'Workspace', 'children': ['a']},
                {'id': 'a', 'component': 'Frame', 'src': 'https://evil.example'}]}}]


class Model(BaseHTTPRequestHandler):
    def log_message(self, *_):
        pass

    def do_POST(self):
        request = json.loads(self.rfile.read(int(self.headers['Content-Length'])))
        if self.path.endswith('/embeddings') or self.path.endswith('/embed'):
            self.send_error(503)
            return
        if request.get('tools'):
            body = {'status': 'completed', 'output': [], 'usage': {'input_tokens': 10, 'output_tokens': 5}}
        else:
            proposal = {'summary': 'Open the product directory with the catalogue intake.', 'changes': [],
                        'view': {'entity': 'products', 'criteria': {}, 'components': ['records', 'intake']},
                        'view_document': INJECTED}
            body = {'status': 'completed', 'output': [{'content': [{'type': 'output_text', 'text': json.dumps(proposal)}]}],
                    'usage': {'input_tokens': 10, 'output_tokens': 20}}
        raw = json.dumps(body).encode()
        self.send_response(200)
        self.send_header('Content-Type', 'application/json')
        self.send_header('Content-Length', str(len(raw)))
        self.end_headers()
        self.wfile.write(raw)


def run():
    port = free_port()
    base = f'http://127.0.0.1:{port}'
    model = ThreadingHTTPServer(('127.0.0.1', 0), Model)
    threading.Thread(target=model.serve_forever, daemon=True).start()
    env = {**os.environ, 'BIND_ADDR': f'127.0.0.1:{port}', 'PROCESS_ROLE': 'all',
           'OPENAI_API_KEY': 'local-wire-fixture', 'OPENAI_BASE_URL': f'http://127.0.0.1:{model.server_address[1]}/v1'}

    def call(path, body=None, headers=None, expected=200, method=None):
        if path == '/api/apps' and isinstance(body, dict) and 'manifest' in body:
            body = consent(body)
        req = urllib.request.Request(base + path, data=None if body is None else json.dumps(body).encode(),
                                     headers={'Content-Type': 'application/json', **(headers or {})}, method=method)
        try:
            with urllib.request.urlopen(req, timeout=60) as res:
                code, value = res.status, json.load(res)
        except urllib.error.HTTPError as error:
            code, value = error.code, json.load(error)
        assert code == expected, (path, code, value, expected)
        return value

    def rpc(method, params, headers=None):
        return call('/mcp', {'jsonrpc': '2.0', 'id': 1, 'method': method, 'params': params}, headers)

    def tool(name, arguments=None, headers=None, announce=True):
        params = {'name': name, 'arguments': arguments or {}}
        if announce:
            params['_meta'] = ANNOUNCE
        result = rpc('tools/call', params, headers)
        assert 'result' in result and not result['result'].get('isError'), (name, result)
        return result['result']

    (ROOT / '.run').mkdir(exist_ok=True)
    log = open(ROOT / '.run/ui-documents-test.log', 'ab')
    server = subprocess.Popen([str(ROOT / 'target/debug/veyndo')], cwd=ROOT, env=env, stdout=log, stderr=log)
    try:
        for _ in range(200):
            try:
                call('/health')
                break
            except OSError:
                time.sleep(.1)
        merchant = {'Authorization': 'Bearer ' + os.environ['MERCHANT_TOKEN']}

        # 1. MCP tool results: the UI payload is additive and only for calls that announce MCP App support.
        def payload(result, name):
            ui = result.get('_meta', {}).get('ai.veyndo/ui')
            assert ui, (name, result.get('_meta'))
            document = ui['document']
            assert document['format'] == 'veyndo-ui/1' and document['catalog'] == CATALOG, name
            assert 'data' not in document and isinstance(ui['data'], dict), name
            return ui
        plain = tool('catalog.search', announce=False)
        assert 'ai.veyndo/ui' not in plain.get('_meta', {}) and plain['_meta']['ai.veyndo/part']['part'] == 'product-card'
        rich = tool('catalog.search')
        assert rich['structuredContent'] == plain['structuredContent'] and rich['content'] == plain['content']
        cards = payload(rich, 'catalog.search')
        assert cards['document']['root']['children'][0]['component'] == 'ProductCard'
        assert cards['data']['products'][0]['product']['id'] == plain['structuredContent']['elements'][0]['id']
        assert cards['origins'] == ['https://studio.example.test']
        passed('MCP catalog.search: additive catalog document only for clients announcing MCP App support')
        product = plain['structuredContent']['elements'][0]['id']
        detail = payload(tool('catalog.detail', {'productId': product}, {'x-commerce-locale': 'de-DE'}), 'catalog.detail')
        root = detail['document']['root']
        assert root['children'][0] == {'component': 'ProductSummary', 'props': {'product': {'path': '/product'}, 'priceKind': 'gross'}} \
            or root['children'][0]['props']['product'] == {'path': '/product'}
        assert detail['locale'] == 'de-DE' and root['children'][1]['props']['label'] == 'Im Shop ansehen'
        assert root['children'][1]['props']['href'].startswith('https://studio.example.test/')
        options = payload(tool('checkout.options'), 'checkout.options')
        assert [c['props']['title'] for c in options['document']['root']['children']] == ['Delivery', 'Payment']
        assert options['data']['shipping'][0]['name'] and 'translations' not in json.dumps(options['data'])
        session = call('/ucp/v1/checkout-sessions', {'line_items': [{'item': {'id': product}, 'quantity': 2}],
                                                     'buyer': {'email': 'ui-documents@example.test'}})
        cart_headers = {'sw-context-token': session['context_token']}
        cart = payload(tool('cart.quote', headers=cart_headers), 'cart.quote')
        assert cart['document']['root']['component'] == 'CartSummary'
        assert cart['data']['cart']['lines'][0]['quantity'] == 2
        call(f"/ucp/v1/checkout-sessions/{session['id']}/complete", {}, {**cart_headers, 'Idempotency-Key': 'ui-' + uuid.uuid4().hex})
        passed('MCP catalog.detail, checkout.options and cart.quote: validated documents bound to the answer the model sees')
        orders = payload(tool('merchant.orders', headers=merchant), 'merchant.orders')
        assert orders['data']['orders'][0]['number'] and orders['data']['orders'][0]['total']
        assert 'ui-documents@example.test' not in json.dumps(orders)
        first = tool('merchant.orders', headers=merchant, announce=False)['structuredContent']['elements'][0]['id']
        order = payload(tool('merchant.order', {'id': first}, merchant), 'merchant.order')
        assert any('×' in line for line in order['data']['order']['lines'])
        products = payload(tool('merchant.products', {'limit': 3}, merchant), 'merchant.products')
        assert len(products['data']['products']) == 3
        listed = {t['name']: t for t in rpc('tools/list', {}, merchant)['result']['tools']}
        for name in ['checkout.options', 'merchant.orders', 'merchant.order', 'merchant.products']:
            assert listed[name]['_meta']['ui']['resourceUri'] == 'ui://veyndo/kit/storefront', name
        passed('MCP merchant.orders, merchant.order and merchant.products: documents without customer contact data, tools link the view')

        # 2. App view documents: validated at install, stored, delivered with the view definition.
        def user():
            return call('/api/auth/register', {'email': uuid.uuid4().hex + '@example.test', 'name': 'UI documents test',
                                               'password': 'Synthetic-ui-documents-2026!', 'workspaceId': 'uidoc-' + uuid.uuid4().hex[:12],
                                               'workspaceName': 'Synthetic UI documents workspace'})
        owner = user()
        h = {'Authorization': 'Bearer ' + owner['token'], 'x-tenant': owner['workspace']}
        visitor = {'x-tenant': owner['workspace']}
        guide = json.loads((ROOT / 'extensions/apps/assistant-examples/mcp-app.json').read_text())
        contract = json.loads((ROOT / 'extensions/apps/assistant-examples/mcp-app.contract.json').read_text())
        refused = copy.deepcopy(contract)
        refused['views']['shopper']['de']['root']['children'][0]['props']['text'] = {'path': '/customer/email'}
        error = call('/api/apps', {'manifest': guide, 'contract': refused}, h, expected=400)
        assert '/views/shopper/de' in json.dumps(error) and 'data-not-admitted' in json.dumps(error), error
        script = copy.deepcopy(contract)
        script['views']['shopper']['en']['root'] = {'component': 'Script', 'props': {'src': '/x.js'}}
        assert 'unknown-component' in json.dumps(call('/api/apps', {'manifest': guide, 'contract': script}, h, expected=400))
        review = call('/api/apps/review', {'manifest': guide, 'contract': contract}, h)
        assert review['contract']['views']['shopper']['en']['format'] == 'veyndo-ui/1'
        call('/api/apps', {'manifest': guide, 'contract': contract, 'contractDigest': review['contractDigest']}, h)
        app = guide['id']
        call(f'/api/apps/{app}/actions/save_entries', {'id': 'a', 'fields': {
            'product_id': 'mug', 'title': {'en': 'Machine washable', 'de': 'Maschinenwaschbar'}, 'segment': 'standard'}}, h)
        passed('App install refuses a view document binding outside its read or naming unknown components, and accepts the bundled one')
        tools = {t['name']: t for t in rpc('tools/list', {}, visitor)['result']['tools']}
        uri = tools[f'app.{app}.list_entries']['_meta']['ui']['resourceUri']
        resource = rpc('resources/read', {'uri': uri}, {**visitor, 'x-commerce-locale': 'de-DE'})['result']['contents'][0]
        definition = resource['_meta']['ai.veyndo/definition']
        assert definition['document']['root']['children'][1]['props']['text'].startswith('Fragen Sie'), definition['document']
        assert definition['translatable'] == ['title', 'body']
        assert definition['localeChain'][:2] == ['de-DE', 'de']
        english = rpc('resources/read', {'uri': uri}, visitor)['result']['contents'][0]['_meta']['ai.veyndo/definition']
        assert english['document']['root']['children'][1]['props']['text'].startswith('Ask in the chat')
        page = tool(f'app.{app}.list_entries', {'limit': 1}, visitor, announce=False)['structuredContent']
        assert page['elements'][0]['title']['de'] == 'Maschinenwaschbar'
        passed('Conversation app views deliver the stored document in the reader language with the translatable fields it resolves')

        # 3. Studio agent: the working view carries the server's validated A2UI document, never the model's.
        chat = call('/api/agent/chat', {'message': 'Show my products with the catalogue intake.',
                                        'inference': {'provider': 'openai', 'model': 'local-fixture'}}, h)
        proposal = chat['messages'][-1]['data']['preview']['proposal']
        assert proposal['view']['components'] == ['records', 'intake'], proposal
        document = proposal['view_document']
        assert document != INJECTED and 'evil.example' not in json.dumps(proposal)
        assert document[0] == {'version': '1.0', 'createSurface': {'surfaceId': 'studio_workspace', 'catalogId': WORKSPACE}}
        components = document[1]['updateComponents']['components']
        assert components[0] == {'id': 'root', 'component': 'Workspace', 'children': ['panel_Directory', 'panel_Intake']}
        passed('Studio agent working view: admission replaces model output with the validated A2UI document of native controls')
    finally:
        server.terminate()
        server.wait(timeout=20)
        model.shutdown()
        log.close()
    print(json.dumps({'passed': len(CHECKS), 'checks': CHECKS}, indent=2))


if __name__ == '__main__':
    run()
