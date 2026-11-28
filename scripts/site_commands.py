#!/usr/bin/env python3
"""Typed page edit commands on the real Rust/PostgreSQL server: manual commands, designer-agent command lists (synthetic model) with
accept/reject, private sandbox save with revision CAS, review and selective publication, stale revisions, refused agent commands and MCP parity."""
import copy, json, os, socket, threading, urllib.error, urllib.request, uuid
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from testing.runtime import ROOT, serve, stop

state = {'mode': 'edit'}
seen = []


class Model(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_POST(self):
        value = json.loads(self.rfile.read(int(self.headers['Content-Length'])))
        if self.path == '/api/embed':
            out = {'embeddings': [[1.0] + [0.0] * 1023 for _ in value['input']]}
        else:
            seen.append(value)
            changes = {
                'edit': [
                    ({'op': 'setText', 'target': 'hero', 'language': 'en-GB', 'value': 'Spring'}, 'Shorter headline'),
                    ({'op': 'insertSection', 'at': 1, 'block': {'id': 'quote', 'kind': 'text', 'text': {'en-GB': 'Loved by 2,000 customers'},
                      'style': {'base': {'tone': 'muted', 'align': 'center'}}}}, 'Social proof after the hero'),
                    ({'op': 'setTheme', 'token': 'accent', 'value': '#c2410c'}, 'Brand colour on all buttons'),
                    # Untrusted output the server must refuse, each on its own.
                    ({'op': 'removeSection', 'target': 'ghost'}, 'Unknown section'),
                    ({'op': 'setLink', 'target': 'hero', 'link': {'kind': 'url', 'target': 'javascript:alert(1)'}}, 'Script link'),
                    ({'op': 'setText', 'target': 'hero', 'language': 'it-IT', 'value': 'Primavera'}, 'Disabled language'),
                    ({'op': 'runScript', 'target': 'hero'}, 'Unknown operation'),
                ],
                'invalid': [
                    ({'op': 'insertSection', 'at': 0, 'block': {'id': 'purchase', 'kind': 'native'}}, 'Native injection'),
                    ({'op': 'setStyle', 'target': 'hero', 'breakpoint': 'base', 'style': {'css': 'position:fixed'}}, 'Raw CSS'),
                ],
                'foreign': [
                    ({'op': 'setLink', 'target': 'hero', 'link': {'kind': 'product', 'target': 'not-our-product'}}, 'Invented product'),
                ],
                # Typed rich text, navigation lists and chrome text from model output.
                'structured': [
                    ({'op': 'setRichText', 'target': 'quote', 'rich': [{'type': 'heading', 'text': 'Why customers return'}, {'type': 'list', 'text': 'Hand finished\nRepairable'}]}, 'Structured story'),
                    ({'op': 'setNavigation', 'items': [{'id': 'sale', 'label': {'en-GB': 'Sale'}, 'link': {'kind': 'category', 'target': 'sale'}}]}, 'Sale in the header'),
                    ({'op': 'setChrome', 'part': 'footer', 'value': 'Handmade in Leipzig'}, 'Footer note in the editing language'),
                ],
                'create': [
                    ({'op': 'insertSection', 'at': 0, 'block': {'id': 'sale_hero', 'kind': 'hero', 'text': {'en-GB': 'Winter sale'}, 'products': ['mug'], 'productMode': 'selected', 'link': {'kind': 'product', 'target': 'mug', 'label': {'en-GB': 'Shop the mug'}}}}, 'Lead with the offer'),
                    ({'op': 'insertSection', 'at': 1, 'block': {'id': 'sale_grid', 'kind': 'products', 'text': {'en-GB': 'In the sale'}, 'products': ['mug'], 'productMode': 'selected', 'style': {'base': {'columns': 4, 'motion': 'fade'}}}}, 'Show the products'),
                    ({'op': 'setPageText', 'field': 'title', 'value': 'Winter sale'}, 'Page title'),
                ],
            }[state['mode']]
            if 'alternatives' in value.get('format', {}).get('required', []):
                good = {'summary': 'Short', 'changes': [{'command': {'op': 'setText', 'target': 'hero', 'language': 'en-GB', 'value': 'Spring'}, 'reason': 'Short'}]}
                bold = {'summary': 'Bold', 'changes': [{'command': {'op': 'setStyle', 'target': 'hero', 'breakpoint': 'base', 'style': {'tone': 'accent', 'align': 'center'}}, 'reason': 'Bold'}]}
                broken = {'summary': 'Broken', 'changes': [{'command': {'op': 'setLink', 'target': 'hero', 'link': {'kind': 'product', 'target': 'invented'}}, 'reason': 'Invented'}]}
                out = {'message': {'content': json.dumps({'alternatives': [good, bold, broken]})}, 'done_reason': 'stop'}
                self.send_response(200)
                self.send_header('Content-Type', 'application/json')
                self.end_headers()
                self.wfile.write(json.dumps(out).encode())
                return
            # Commands come back as objects (constrained decoding may add stray fields) or as JSON text.
            body = {'summary': 'Synthetic edit plan', 'changes': [
                {'command': json.dumps(c) if i == 1 else {**c, **({'breakpoint': 'base', 'at': 0} if c.get('op') == 'setText' else {})}, 'reason': r}
                for i, (c, r) in enumerate(changes)]}
            out = {'message': {'content': json.dumps(body)}, 'done_reason': 'stop'}
        self.send_response(200)
        self.send_header('Content-Type', 'application/json')
        self.end_headers()
        self.wfile.write(json.dumps(out).encode())


model = ThreadingHTTPServer(('127.0.0.1', 0), Model)
threading.Thread(target=model.serve_forever, daemon=True).start()
with socket.socket() as sock:
    sock.bind(('127.0.0.1', 0))
    port = sock.getsockname()[1]
base = f'http://127.0.0.1:{port}'
env = {**os.environ, 'BIND_ADDR': f'127.0.0.1:{port}', 'OLLAMA_URL': f'http://127.0.0.1:{model.server_port}', 'PROCESS_ROLE': 'all'}
(ROOT / 'artifacts').mkdir(exist_ok=True)
log = (ROOT / 'artifacts/site-commands.log').open('w')
process = serve(env, base, log)


def call(path, body=None, h=None, status=200, method=None):
    request = urllib.request.Request(base + path, data=None if body is None else json.dumps(body).encode(),
                                     headers={'Content-Type': 'application/json', **(h or {})}, method=method)
    try:
        with urllib.request.urlopen(request, timeout=60) as response:
            code, result = response.status, json.load(response)
    except urllib.error.HTTPError as error:
        code, result = error.code, json.load(error)
    assert code in (status if isinstance(status, tuple) else (status,)), (path, code, status, result)
    return result


def account(label):
    tag = uuid.uuid4().hex[:10]
    return call('/api/auth/register', {'workspaceId': label + '-' + tag, 'workspaceName': label, 'name': label,
                                       'email': label + '-' + tag + '@example.test', 'password': 'Synthetic-workspace-2026!'})


def headers(user, tenant=None):
    return {'x-tenant': tenant or user['workspace'], 'Authorization': 'Bearer ' + user['token']}


def page(h, id='home'):
    return next(p for p in call('/api/apps/site_builder/actions/editor_pages', {}, h)['elements'] if p['id'] == id)


def commands(h, revision, list_, status=200):
    return call('/api/merchant/site/commands', {'id': 'home', 'revision': revision, 'commands': list_}, h, status)


try:
    owner = account('site-commands')
    live = headers(owner)
    public = {'x-tenant': owner['workspace']}
    from testing.app_approval import consent
    stage = call('/api/environments', {'name': 'Spring redesign'}, live)['id']
    private = headers(owner, stage)
    call('/api/apps', consent({'builtIn': 'site_builder'}), private)
    fields = {'channel': 'default', 'slug': 'home', 'title': {'en-GB': 'Shop'}, 'kind': 'landing', 'status': 'published', 'starts_at': None,
              'content': {'blocks': [{'id': 'hero', 'kind': 'hero', 'text': {'en-GB': 'The spring collection is here'}},
                                     {'id': 'grid', 'kind': 'products', 'products': ['mug'], 'productMode': 'selected'}]},
              'theme': {}, 'seo': None, 'author': None, 'category': None}
    assert call('/api/apps/site_builder/actions/save_page', {'id': 'home', 'revision': 0, 'fields': fields}, private)['revision'] == 1

    # 1. A manual edit is a command list too: breakpoint style, button link and the header chrome.
    manual = commands(private, 1, [
        {'op': 'setStyle', 'target': 'grid', 'breakpoint': 'mobile', 'style': {'columns': 1}},
        {'op': 'setLink', 'target': 'hero', 'link': {'kind': 'product', 'target': 'mug', 'label': {'en-GB': 'Shop the mug'}}},
        {'op': 'setChrome', 'part': 'announcement', 'language': 'en-GB', 'value': 'Free shipping this week'},
    ])
    assert manual['revision'] == 2 and manual['published'] is False
    assert [a['inverse']['op'] for a in manual['applied']] == ['setStyle', 'setLink', 'setChrome']
    current = page(private)
    assert current['content']['blocks'][1]['style'] == {'mobile': {'columns': 1}}
    assert current['theme']['chrome']['announcement'] == {'en-GB': 'Free shipping this week'}
    # The inverse list undoes the whole manual step exactly.
    undone = commands(private, 2, manual['inverse'])
    assert 'style' not in page(private)['content']['blocks'][1] and 'chrome' not in page(private)['theme']
    redone = commands(private, undone['revision'], [
        {'op': 'setStyle', 'target': 'grid', 'breakpoint': 'mobile', 'style': {'columns': 1}},
        {'op': 'setChrome', 'part': 'announcement', 'language': 'en-GB', 'value': 'Free shipping this week'}])
    revision = redone['revision']
    print('PASS manual command lists save the private draft with exact inverses (style per breakpoint, button link, header chrome)')

    # 2. The agent returns a command list for the selection; invalid commands are refused one by one.
    calls = len(seen)
    plan = call('/api/merchant/site/edit', {'id': 'home', 'revision': revision, 'instruction': 'Make this headline shorter, add a testimonial after it and use our brand colour',
                                             'selection': ['hero'], 'breakpoint': 'base'}, private)
    assert len(seen) == calls + 1
    prompt = seen[-1]['messages'][-1]['content']
    assert 'Selected sections (in order): ["hero"]' in prompt and 'setStyle' in prompt
    assert seen[-1]['format']['properties']['changes']['items']['properties']['command']['properties']['op']['enum'][0] == 'insertSection'
    assert [c['command']['op'] for c in plan['changes']] == ['setText', 'insertSection', 'setTheme'], json.dumps(plan)[:1500]
    assert [(r['index'], r['code']) for r in plan['refused']] == [(3, 'unknownTarget'), (4, 'invalidValue'), (5, 'invalidLanguage'), (6, 'unknownCommand')]
    assert plan['changes'][0]['inverse'] == {'op': 'setText', 'target': 'hero', 'language': 'en-GB', 'value': 'The spring collection is here'}
    assert plan['changes'][0]['outsideSelection'] is False and plan['changes'][2]['target'] == 'theme.accent'
    explanation = plan['explanation']
    assert len(explanation['actions']) == 3 and all(a['rationale']['untrusted'] and a['rationale']['origin'] == 'model' for a in explanation['actions'])
    assert {s['type'] for s in explanation['sources']} == {'instruction', 'document', 'model'}
    assert next(s for s in explanation['sources'] if s['type'] == 'document')['revision'] == revision
    assert page(private)['revision'] == revision, 'Agent edits are proposals until the merchant accepts them'
    print('PASS selection-aware agent command list: validated against the page, per-change inverse and explanation, invalid commands refused, page untouched')

    # 3. The merchant accepts the headline and testimonial, rejects the theme change, and saves.
    accepted = [c['command'] for c in plan['changes'] if c['target'] != 'theme.accent']
    saved = commands(private, revision, accepted)
    after = page(private)
    assert [b['id'] for b in after['content']['blocks']] == ['hero', 'quote', 'grid']
    assert after['content']['blocks'][0]['text']['en-GB'] == 'Spring' and 'accent' not in after['theme']
    # 4. A stale revision (another tab saved meanwhile) is refused without change.
    commands(private, revision, [{'op': 'setText', 'target': 'hero', 'language': 'en-GB', 'value': 'Stale'}], 409)
    call('/api/merchant/site/edit', {'id': 'home', 'revision': revision, 'instruction': 'Anything'}, private, 409)
    assert page(private)['revision'] == saved['revision']
    print('PASS accept some / reject some → one private save; stale revisions refused for commands and agent edits')

    # 5. Model output that would break the page or invent IDs is refused entirely.
    state['mode'] = 'invalid'
    refused = call('/api/merchant/site/edit', {'id': 'home', 'revision': saved['revision'], 'instruction': 'Break it'}, private)
    assert not refused['changes'] and [r['code'] for r in refused['refused']] == ['nativeSection', 'invalidValue']
    state['mode'] = 'foreign'
    call('/api/merchant/site/edit', {'id': 'home', 'revision': saved['revision'], 'instruction': 'Link a product'}, private, 400)
    commands(private, saved['revision'], [{'op': 'setLink', 'target': 'hero', 'link': {'kind': 'product', 'target': 'not-our-product'}}], 400)
    commands(private, saved['revision'], [{'op': 'setText', 'target': 'hero', 'language': 'en-GB', 'value': 'x', 'script': '<b>'}], 400)
    commands(private, saved['revision'], [], 400)
    assert page(private)['revision'] == saved['revision']
    print('PASS invalid agent commands (native injection, raw CSS, foreign product) and malformed command lists refused; page unchanged')

    # 6. Live shops are never edited by commands; MCP reaches the same operation in the sandbox.
    # The live shop is refused before any page is read (no sandbox), so nothing there can change.
    refusal = call('/api/merchant/site/commands', {'id': 'home', 'revision': 1, 'commands': accepted}, live, 400)
    assert 'sandbox' in json.dumps(refusal)
    tools = {t['name']: t for t in call('/mcp', {'jsonrpc': '2.0', 'id': 1, 'method': 'tools/list'}, private)['result']['tools']}
    assert {'merchant.site.edit', 'merchant.site.commands'} <= set(tools)
    via = call('/mcp', {'jsonrpc': '2.0', 'id': 2, 'method': 'tools/call', 'params': {'name': 'merchant.site.commands', 'arguments': {
        'id': 'home', 'revision': saved['revision'], 'commands': [{'op': 'setPageText', 'field': 'description', 'language': 'en-GB', 'value': 'Spring shop'}]}}}, private)
    assert not via['result'].get('isError'), via
    contracts = call('/mcp', {'jsonrpc': '2.0', 'id': 3, 'method': 'tools/call', 'params': {
        'name': 'merchant.operations.list', 'arguments': {'names': ['merchant.site.commands', 'merchant.site.edit']}}}, private)
    listed = json.dumps(contracts)
    assert 'merchant.site.commands' in listed and 'reversible' in listed
    print('PASS live shop refused; MCP tools/list and tools/call reach the same validated command operation with typed facts')

    # 7. Review and publish: only the reviewed release makes the draft live.
    # Before the release the live shop does not even have the app.
    call('/store-api/apps/site_builder/actions/pages', {}, public, 404)
    diff = call('/api/environments/' + stage + '/diff', h=live)['changes']
    selected = [{'key': c['key'], 'digest': c['digest']} for c in diff if c['key'] in ('app:site_builder', 'appdata:site_builder:pages:home')]
    assert len(selected) == 2, diff
    call('/api/environments/' + stage + '/release', {'approve': True, 'selections': selected}, live)
    published = call('/store-api/apps/site_builder/actions/pages', {}, public)['elements'][0]
    assert [b['id'] for b in published['content']['blocks']] == ['hero', 'quote', 'grid']
    assert published['content']['blocks'][0]['text']['en-GB'] == 'Spring'
    assert published['theme']['chrome']['announcement']['en-GB'] == 'Free shipping this week'
    assert published['seo'] == {'description': {'en-GB': 'Spring shop'}}
    print('PASS manual edit → agent command list → accept/reject → save → review → publish on the real release path')

    # 8. Agent edits are review tasks: listed in the Studio queue, decided from the designer or approved as a whole.
    current = page(private)
    state['mode'] = 'structured'
    structured = call('/api/merchant/site/edit', {'id': 'home', 'revision': current['revision'], 'instruction': 'Structure the story, add a sale link and a footer', 'language': 'en-GB'}, private)
    assert not structured['refused'], structured['refused']
    ops = [c['command']['op'] for c in structured['changes']]
    assert ops == ['setRichText', 'setNavigation', 'setChrome'], ops
    assert structured['changes'][0]['command']['value'][0] == {'type': 'heading', 'text': 'Why customers return'}
    assert structured['changes'][2]['command']['language'] == 'en-GB', 'missing language becomes the editing language'
    queue = call('/api/agent/tasks', h=private)['tasks']
    task = next(t for t in queue if t['id'] == structured['taskId'])
    assert task['preview']['source'] == 'site.designer' and task['preview']['kind'] == 'commands' and not task['applied']
    assert task['preview']['page'] == 'home' and task['preview']['revision'] == current['revision']
    assert len(task['preview']['changes']) == 3 and task['preview']['explanation']['actions']
    # Approving the whole task in the queue applies every change through the revision-bound page save.
    call('/api/merchant/site/apply', {'taskId': structured['taskId'], 'approve': True}, private)
    approved = page(private)
    assert approved['revision'] == current['revision'] + 1
    assert approved['theme']['chrome']['navigation'][0]['link'] == {'kind': 'category', 'target': 'sale'}
    assert approved['theme']['chrome']['footer'] == {'en-GB': 'Handmade in Leipzig'}
    # A designer decision closes the task once; a second decision conflicts.
    state['mode'] = 'edit'
    plan = call('/api/merchant/site/edit', {'id': 'home', 'revision': approved['revision'], 'instruction': 'Shorter headline', 'selection': ['hero']}, private)
    kept = [plan['changes'][0]['command']]
    saved = call('/api/merchant/site/commands', {'id': 'home', 'revision': approved['revision'], 'commands': kept, 'taskId': plan['taskId'],
                                                  'decision': {'accepted': ['change_1'], 'rejected': ['change_2', 'change_3']}}, private)
    assert saved['decided']['accepted'] == 1 and saved['decided']['rejected'] == 2
    call('/api/merchant/site/commands', {'taskId': plan['taskId'], 'decision': {'accepted': [], 'rejected': []}}, private, 409)
    decided = next(t for t in call('/api/agent/tasks', h=private)['tasks'] if t['id'] == plan['taskId'])
    assert decided['applied'] and decided['preview']['decision']['rejected'] == ['change_2', 'change_3']
    print('PASS agent edits are review tasks: Studio queue, whole-task approval, per-change decision recorded once')

    # 9. Variants: each alternative is checked on its own; an invalid one is refused, the others become tasks.
    head = page(private)
    options = call('/api/merchant/site/edit', {'id': 'home', 'revision': head['revision'], 'instruction': 'Show me 3 hero options', 'selection': ['hero'], 'variants': 3}, private)
    alternatives = options['alternatives']
    assert len(alternatives) == 3
    assert [len(a['changes']) for a in alternatives] == [1, 1, 0]
    assert alternatives[2]['refused'][0]['code'] == 'invalidPage' and not alternatives[2].get('taskId')
    assert all(a['taskId'] for a in alternatives[:2])
    call('/api/merchant/site/edit', {'id': 'home', 'revision': head['revision'], 'instruction': 'x', 'variants': 4}, private, 400)
    # 10. Create a complete page: a new private record filled by the agent with real products.
    landing = {'channel': 'default', 'slug': 'winter-sale', 'title': {'en-GB': 'Winter sale'}, 'kind': 'landing', 'status': 'draft', 'starts_at': None,
               'content': {'blocks': []}, 'theme': {}, 'seo': None, 'author': None, 'category': None}
    created = call('/api/apps/site_builder/actions/save_page', {'id': 'winter', 'revision': 0, 'fields': landing}, private)
    state['mode'] = 'create'
    made = call('/api/merchant/site/edit', {'id': 'winter', 'revision': created['revision'], 'instruction': 'Build a landing page for our winter sale', 'mode': 'create', 'language': 'en-GB'}, private)
    assert [c['target'] for c in made['changes']] == ['sale_hero', 'sale_grid', 'page.title'], made
    prompt = seen[-1]['messages'][-1]['content']
    assert 'Mode: create a complete page' in prompt and '"mug"' in prompt, 'real products are offered to the agent'
    call('/api/merchant/site/commands', {'id': 'winter', 'revision': created['revision'], 'commands': [c['command'] for c in made['changes']], 'taskId': made['taskId'],
                                         'decision': {'accepted': ['change_1', 'change_2', 'change_3'], 'rejected': []}}, private)
    winter = page(private, 'winter')
    assert [b['id'] for b in winter['content']['blocks']] == ['sale_hero', 'sale_grid']
    assert winter['content']['blocks'][1]['style']['base'] == {'columns': 4, 'motion': 'fade'}
    print('PASS variants checked one by one (invalid alternative refused) and a complete page created from real products')

    # 11. Reusable sections: a global-… page shown inside others; only valid references are stored.
    shared = {**landing, 'slug': 'global-free-shipping', 'kind': 'page', 'status': 'published', 'title': {'en-GB': 'Free shipping'},
              'content': {'blocks': [{'id': 'note', 'kind': 'text', 'text': {'en-GB': 'Free shipping over 50 EUR'}}]}}
    call('/api/apps/site_builder/actions/save_page', {'id': 'shared', 'revision': 0, 'fields': shared}, private)
    winter = page(private, 'winter')
    call('/api/merchant/site/commands', {'id': 'winter', 'revision': winter['revision'], 'commands': [
        {'op': 'insertSection', 'at': 2, 'block': {'id': 'shipping', 'kind': 'global', 'global': 'global-free-shipping', 'text': {}},
         }]}, private)
    commands(private, page(private)['revision'], [{'op': 'insertSection', 'at': 0, 'block': {'id': 'bad', 'kind': 'global', 'global': 'about'}}], 400)
    commands(private, page(private)['revision'], [{'op': 'setImage', 'target': 'hero', 'image': '/media/demo/../../etc/passwd'}], 400)
    commands(private, page(private)['revision'], [{'op': 'setStyle', 'target': 'hero', 'breakpoint': 'mobile', 'style': {'width': 'two-thirds', 'ratio': 'wide', 'focalX': 20}}])
    assert page(private, 'winter')['content']['blocks'][2]['global'] == 'global-free-shipping'
    print('PASS reusable sections, column spans and crop tokens validated on the server; traversal and foreign references refused')
finally:
    stop(process)
    log.close()
    model.shutdown()
