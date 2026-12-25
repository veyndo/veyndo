#!/usr/bin/env python3
"""Typed page edit commands on the real Rust/PostgreSQL server: manual commands, designer-agent command lists (synthetic model) with
accept/reject, private sandbox save with revision CAS, review and selective publication, stale revisions, refused agent commands, protected sections and MCP parity."""
import copy, json, os, socket, threading, urllib.error, urllib.request, uuid
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from testing.native_tools import response as native_response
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
            if state['mode'] in ('regenerate', 'assistant'):
                # A whole-page design (two alternatives), or the general assistant proposing a page save.
                proposal = state['reply'] if state['mode'] == 'regenerate' else {
                    'summary': 'Rewrite the campaign page', 'changes': [], 'app_action': {
                        'app': 'site_builder', 'action': 'save_page', 'arguments_json': json.dumps(state['reply'])}}
                # The assistant first decides which reads it needs; this one needs none.
                out = native_response(value, {'tool_calls': []}, 'ollama') if value.get('tools') else {
                    'message': {'role': 'assistant', 'content': json.dumps(proposal)}, 'done': True, 'done_reason': 'stop'}
                self.send_response(200)
                self.send_header('Content-Type', 'application/json')
                self.end_headers()
                self.wfile.write(json.dumps(out).encode())
                return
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
                # Cinematic output: a real page image passes, an invented one is refused on its own.
                'cinematic': [
                    ({'op': 'insertSection', 'at': 0, 'block': {'id': 'opening', 'kind': 'part', 'text': {}, 'part': {'id': 'cinema-hero', 'version': 1,
                      'config': {'headline': {'en-GB': 'The winter edit'}, 'image': state.get('image', ''), 'overlay': 40}}}}, 'Cinematic opening'),
                    ({'op': 'insertSection', 'at': 1, 'block': {'id': 'dreamed', 'kind': 'part', 'text': {}, 'part': {'id': 'cinema-split', 'version': 1,
                      'config': {'headline': {'en-GB': 'Detail'}, 'image': '/media/demo/fashion/invented-detail.webp'}}}}, 'Invented image'),
                    ({'op': 'insertSection', 'at': 1, 'block': {'id': 'broken', 'kind': 'part', 'text': {}, 'part': {'id': 'cinema-hero', 'version': 1,
                      'config': {'subline': {'en-GB': 'No headline'}}}}}, 'Incomplete element'),
                    ({'op': 'setStyle', 'target': 'opening', 'breakpoint': 'base', 'style': {'scroll': {'start': 0, 'end': 60, 'from': {'scale': 115}, 'to': {}}}}, 'Slow zoom'),
                ],
                # A model that ignores protected sections: only the last command leaves them alone.
                'overreach': [
                    ({'op': 'setText', 'target': 'opening', 'language': 'en-GB', 'value': 'Model headline'}, 'Rewrite the headline'),
                    ({'op': 'removeSection', 'target': 'story'}, 'Drop the story'),
                    ({'op': 'moveSection', 'target': 'story', 'to': 0}, 'Story first'),
                    ({'op': 'insertSection', 'at': 0, 'block': {'id': 'banner', 'kind': 'text', 'text': {'en-GB': 'Above the opening'}}}, 'Banner on top'),
                    ({'op': 'setProtected', 'target': 'opening', 'protected': False}, 'Lift the protection'),
                    ({'op': 'setText', 'target': 'usp', 'language': 'en-GB', 'value': 'Repaired for life'}, 'Clearer promise'),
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

    # 12. Nested column grids: nest, place a section in a column, refuse forms and grids inside columns, take apart.
    cols = {**landing, 'slug': 'columns-lab', 'kind': 'page', 'status': 'published', 'title': {'en-GB': 'Columns'},
            'content': {'blocks': [{'id': n, 'kind': 'text', 'text': {'en-GB': n.title()}} for n in ('one', 'two', 'three')]}}
    call('/api/apps/site_builder/actions/save_page', {'id': 'cols', 'revision': 0, 'fields': cols}, private)
    def on_cols(list_, status=200):
        return call('/api/merchant/site/commands', {'id': 'cols', 'revision': page(private, 'cols')['revision'], 'commands': list_}, private, status)
    on_cols([{'op': 'nestSections', 'block': {'id': 'pair', 'kind': 'columns', 'text': {}},
              'cells': [{'id': 'left', 'span': {'base': 4, 'mobile': 6}, 'members': ['one']}, {'id': 'right', 'members': ['two']}]}])
    grid = page(private, 'cols')['content']['blocks'][0]
    assert grid['kind'] == 'columns' and [c['blocks'][0]['id'] for c in grid['cells']] == ['one', 'two'], grid
    on_cols([{'op': 'insertSection', 'at': 1, 'parent': {'section': 'pair', 'cell': 'left'}, 'block': {'id': 'four', 'kind': 'text', 'text': {'en-GB': 'Four'}}}])
    on_cols([{'op': 'insertSection', 'at': 0, 'parent': {'section': 'pair', 'cell': 'right'}, 'block': {'id': 'nested', 'kind': 'columns', 'text': {}, 'cells': [{'id': 'c', 'blocks': []}]}}], 400)
    on_cols([{'op': 'insertSection', 'at': 0, 'parent': {'section': 'pair', 'cell': 'right'}, 'block': {'id': 'signup', 'kind': 'form', 'text': {}}}], 400)
    on_cols([{'op': 'setCellSpan', 'target': 'pair', 'cell': 'right', 'breakpoint': 'base', 'span': 7}], 400)
    on_cols([{'op': 'moveSection', 'target': 'three', 'to': 0, 'parent': {'section': 'pair', 'cell': 'right'}}])
    assert [b['id'] for b in page(private, 'cols')['content']['blocks'][0]['cells'][1]['blocks']] == ['three', 'two']
    # A stored page is checked on save too: a column grid inside a column is refused even without commands.
    broken = page(private, 'cols')
    broken['content']['blocks'][0]['cells'][0]['blocks'].append({'id': 'deep', 'kind': 'columns', 'text': {}, 'cells': [{'id': 'x', 'blocks': []}]})
    call('/api/apps/site_builder/actions/save_page', {'id': 'cols', 'revision': broken['revision'], 'fields': {k: v for k, v in broken.items() if k not in ('id', 'revision')}}, private, 400)
    on_cols([{'op': 'unnestSection', 'target': 'pair'}])
    assert [b['id'] for b in page(private, 'cols')['content']['blocks']] == ['one', 'four', 'three', 'two']
    print('PASS nested column grids: nest, place and move into columns, spans bounded, no forms or grids inside columns, unnest')

    # 13. Page media: images only, private to the sandbox, released together with the page that shows them.
    def upload(h, name, mime, data, status=200):
        boundary = uuid.uuid4().hex
        body = (f'--{boundary}\r\nContent-Disposition: form-data; name="file"; filename="{name}"\r\nContent-Type: {mime}\r\n\r\n').encode() + data + f'\r\n--{boundary}--\r\n'.encode()
        request = urllib.request.Request(base + '/api/merchant/site/media', data=body, headers={**h, 'Content-Type': 'multipart/form-data; boundary=' + boundary})
        try:
            with urllib.request.urlopen(request, timeout=60) as response:
                code, result = response.status, json.load(response)
        except urllib.error.HTTPError as error:
            code, result = error.code, json.load(error)
        assert code in (status if isinstance(status, tuple) else (status,)), (code, result)
        return result
    webp = (ROOT / 'frontend/public/media/demo/fashion/bag.webp').read_bytes()
    image = upload(private, 'bag.webp', 'image/webp', webp)
    assert image['url'] == '/store-api/site-media/' + image['id'] and image['mime'] == 'image/webp', image
    upload(private, 'note.gif', 'image/gif', b'GIF89a' + bytes(20), (400, 415))
    upload(private, 'fake.png', 'image/png', b'not an image at all', (400, 415))
    assert [m['id'] for m in call('/api/merchant/site/media', h=private)['elements']] == [image['id']]
    def fetch(path, h=None):
        try:
            with urllib.request.urlopen(urllib.request.Request(base + path, headers=h or {}), timeout=30) as response:
                return response.status, response.read()
        except urllib.error.HTTPError as error:
            return error.code, b''
    assert fetch(image['url'], private) == (200, webp)
    assert fetch(image['url'] + '?shop=' + stage)[0] == 401, 'sandbox images stay private'
    other = account('site-media-other')
    assert fetch(image['url'], headers(other))[0] == 404, 'another shop never reads the image'
    commands(private, page(private)['revision'], [{'op': 'setImage', 'target': 'hero', 'image': image['url']}])
    diff = call('/api/environments/' + stage + '/diff', h=live)['changes']
    pick = lambda *keys: [{'key': c['key'], 'digest': c['digest']} for c in diff if c['key'] in keys]
    call('/api/environments/' + stage + '/release', {'approve': True, 'selections': pick('appdata:site_builder:pages:home')}, live, 409)
    call('/api/environments/' + stage + '/release', {'approve': True, 'selections': pick('appdata:site_builder:pages:home', 'sitemedia:' + image['id'])}, live)
    assert fetch(image['url'] + '?shop=' + owner['workspace']) == (200, webp), 'released images load publicly'
    # The next sandbox starts with the shop's page images, so its designer draws them and nothing counts as changed.
    later = call('/api/environments', {'name': 'Later'}, live)['id']
    assert fetch(image['url'], headers(owner, later)) == (200, webp), 'a new sandbox shows the images of its pages'
    assert not call('/api/environments/' + later + '/diff', h=live)['changes']
    print('PASS page media: sniffed image types, private sandbox delivery, tenant isolation, released only together with its page')

    # 14. Named versions: a label keeps a version, is bounded and shows in the history.
    history = '/api/apps/site_builder/entities/pages/home/history'
    versions = call(history, h=private)['versions']
    assert {(v['actor'], v['actorName']) for v in versions} == {(owner['user']['id'], 'site-commands')}, versions[0]
    revision = versions[-1]['revision']
    call(f'{history}/{revision}/label', {'label': 'Spring launch'}, private, method='PUT')
    call(f'{history}/{revision}/label', {'label': 'x' * 81}, private, 400, method='PUT')
    assert next(v for v in call(history, h=private)['versions'] if v['revision'] == revision)['label'] == 'Spring launch'
    # The recent history keeps 20 versions; a named version is a copy and survives later saves.
    cols_history = '/api/apps/site_builder/entities/pages/cols/history'
    kept = page(private, 'cols')['revision']
    call(f'{cols_history}/{kept}/label', {'label': 'Before the sale'}, private, method='PUT')
    for n in range(22):
        on_cols([{'op': 'setText', 'target': 'one', 'language': 'en-GB', 'value': f'One {n}'}])
    listed = call(cols_history, h=private)['versions']
    assert len(listed) == 21 and kept < listed[-2]['revision'] - 1 and listed[-1] == {**listed[-1], 'revision': kept, 'label': 'Before the sale'}, [(v['revision'], v['label']) for v in listed]
    assert listed[-1]['fields']['content']['blocks'][0]['id'] == 'one'
    call(f'{cols_history}/{kept}/label', {'label': None}, private, method='PUT')
    assert kept not in [v['revision'] for v in call(cols_history, h=private)['versions']]
    print('PASS named versions: labelled, bounded, kept beyond the 20 recent versions, unnamed again')

    # 15. A/B page tests: prepared in the sandbox, carried by the reviewed release as a live draft, never self-applying.
    design = {'title': 'Home vs B', 'locale': 'en-GB', 'channel': 'default', 'control': 'page:home', 'treatment': 'page:home-b',
              'currency': 'EUR', 'durationHours': 24, 'settlementDays': 14, 'minimumPerArm': 100, 'outcomeCapMinor': 10000, 'cupedTheta': 0}
    call('/api/intelligence/experiment.create', {'design': {**design, 'automation': {'finish': True, 'apply': True}}, 'approve': True}, private, 400)
    experiment = call('/api/intelligence/experiment.create', {'design': design, 'approve': True}, private)['id']
    variant = {**page(private), 'slug': 'home-b'}
    variant['theme'] = {k: v for k, v in variant['theme'].items() if k not in ('chrome', 'brand')}
    call('/api/apps/site_builder/actions/save_page', {'id': 'homeb', 'revision': 0, 'fields': {k: v for k, v in variant.items() if k not in ('id', 'revision')}}, private)
    diff = call('/api/environments/' + stage + '/diff', h=live)['changes']
    pick = lambda *keys: [{'key': c['key'], 'digest': c['digest']} for c in diff if c['key'] in keys]
    unit = 'experiment:' + experiment
    assert unit in [c['key'] for c in diff], [c['key'] for c in diff]
    call('/api/environments/' + stage + '/release', {'approve': True, 'selections': pick(unit)}, live, 409)
    call('/api/environments/' + stage + '/release', {'approve': True, 'selections': pick(unit, 'appdata:site_builder:pages:homeb')}, live)
    released = [e for e in call('/api/intelligence/experiments', {}, live)['experiments'] if e['id'] == experiment]
    assert released and released[0]['state'] == 'draft' and released[0]['design']['treatment'] == 'page:home-b', released
    assert unit not in [c['key'] for c in call('/api/environments/' + stage + '/diff', h=live)['changes']]
    print('PASS A/B page tests: page arms only without self-apply, released with both pages as a live draft awaiting its own start')

    # 16. Cinematic experiences: validated elements, scroll scenes, an app element animated like a native one, and an agent that uses only real media.
    cine = {**landing, 'slug': 'winter-edit', 'kind': 'landing', 'status': 'published', 'title': {'en-GB': 'Winter edit'}, 'content': {'blocks': [
        {'id': 'opening', 'kind': 'part', 'text': {}, 'part': {'id': 'cinema-hero', 'version': 1, 'config': {'headline': {'en-GB': 'Winter edit'}, 'image': image['url'], 'cta': {'kind': 'product', 'target': 'mug'}}},
         'style': {'base': {'scroll': {'start': 0, 'end': 60, 'from': {'scale': 112}, 'to': {}}}, 'mobile': {'scroll': {'start': 0, 'end': 40, 'from': {'opacity': 0}, 'to': {}}}}},
        {'id': 'look', 'kind': 'part', 'text': {}, 'part': {'id': 'cinema-lookbook', 'version': 1, 'config': {'image': image['url'], 'headline': {'en-GB': 'The look'}, 'hotspots': [{'productId': 'mug', 'x': 40, 'y': 60}]}}},
        {'id': 'ticker', 'kind': 'part', 'text': {}, 'part': {'id': 'cinema-marquee', 'version': 1, 'config': {'items': [{'en-GB': 'New'}, {'en-GB': 'Limited'}]}}},
        {'id': 'clock', 'kind': 'part', 'text': {}, 'part': {'id': 'cinema-countdown', 'version': 1, 'config': {'headline': {'en-GB': 'Ends soon'}, 'endsAt': '2030-01-01T00:00:00Z'}}},
        {'id': 'stage', 'kind': 'part', 'text': {}, 'part': {'id': 'cinema-stage', 'version': 1, 'config': {'items': [
            {'kind': 'text', 'x': 1, 'y': 1, 'w': 6, 'h': 2, 'text': {'en-GB': 'New season'}, 'size': 'xl', 'motion': 'rise'},
            {'kind': 'app', 'x': 7, 'y': 1, 'w': 6, 'h': 4, 'element': {'app': 'cinema_highlights', 'surface': 'highlight_cards'}, 'motion': 'zoom'}]}}},
    ]}}
    call('/api/apps/site_builder/actions/save_page', {'id': 'cine', 'revision': 0, 'fields': cine}, private)
    for bad, why in [
        (('opening', {'headline': {'en-GB': 'x'}, 'video': 'https://cdn.example/a.mp4'}), 'video without poster'),
        (('look', {'image': image['url'], 'hotspots': [{'productId': 'not-ours', 'x': 1, 'y': 1}]}), 'foreign product'),
        (('ticker', {'items': [{'en-GB': 'x'}] * 11}), 'too many items'),
        (('clock', {'headline': {}, 'endsAt': 'soon'}), 'not a date'),
        (('opening', {'headline': {'en-GB': 'x'}, 'image': 'javascript:alert(1)'}), 'script image'),
    ]:
        broken = page(private, 'cine')
        next(b for b in broken['content']['blocks'] if b['id'] == bad[0])['part']['config'] = bad[1]
        call('/api/apps/site_builder/actions/save_page', {'id': 'cine', 'revision': broken['revision'], 'fields': {k: v for k, v in broken.items() if k not in ('id', 'revision')}}, private, 400)
    def on_cine(list_, status=200):
        return call('/api/merchant/site/commands', {'id': 'cine', 'revision': page(private, 'cine')['revision'], 'commands': list_}, private, status)
    on_cine([{'op': 'setPart', 'target': 'ticker', 'config': {'items': [{'en-GB': 'Last days'}], 'speed': 'fast'}}])
    on_cine([{'op': 'setPart', 'target': 'ticker', 'config': {'items': []}}], 400)
    on_cine([{'op': 'setStyle', 'target': 'look', 'breakpoint': 'tablet', 'style': {'scroll': {'start': 0, 'end': 50, 'from': {'rotate': 31}, 'to': {}}}}], 400)
    on_cine([{'op': 'setStyle', 'target': 'look', 'breakpoint': 'tablet', 'style': {'motion': 'blur', 'scroll': {'start': 0, 'end': 50, 'from': {'x': -120, 'opacity': 0}, 'to': {}}}}])
    # The bundled example app contributes an element that is placed and animated like a native section.
    highlights = json.loads((ROOT / 'extensions/apps/cinema-highlights/manifest.json').read_text())
    call('/api/apps', consent({'manifest': highlights}), private)
    assert any(e['app'] == 'cinema_highlights' for e in call('/api/merchant/site/context', h=private)['elements'])
    on_cine([{'op': 'insertSection', 'at': 5, 'block': {'id': 'highlights', 'kind': 'app', 'text': {}, 'extension': {'app': 'cinema_highlights', 'surface': 'highlight_cards'},
              'style': {'base': {'motion': 'slide', 'scroll': {'start': 0, 'end': 50, 'from': {'opacity': 0, 'y': 80}, 'to': {}}}}}}])
    stored = page(private, 'cine')
    assert [b['id'] for b in stored['content']['blocks']] == ['opening', 'look', 'ticker', 'clock', 'stage', 'highlights']
    assert stored['content']['blocks'][1]['style']['tablet']['scroll']['from'] == {'x': -120, 'opacity': 0}
    # The agent: a real page image passes; an invented image and an incomplete element are refused on their own.
    state['mode'], state['image'] = 'cinematic', image['url']
    plan = call('/api/merchant/site/edit', {'id': 'home', 'revision': page(private)['revision'], 'instruction': 'Make this more cinematic', 'language': 'en-GB'}, private)
    assert [c['command']['op'] for c in plan['changes']] == ['insertSection', 'setStyle'], json.dumps(plan)[:1200]
    assert [(r['index'], r['code']) for r in plan['refused']] == [(1, 'unknownMedia'), (2, 'invalidValue')], plan['refused']
    schema = seen[-1]['format']['properties']['changes']['items']['properties']['command']['properties']
    assert any(v.get('properties', {}).get('id', {}).get('const') == 'cinema-stage' for v in schema['block']['properties']['part']['anyOf'])
    assert 'never invent image paths' in seen[-1]['messages'][-1]['content']
    print('PASS cinematic elements and scroll scenes validated per command and on save, app element animated like a native section, agent limited to real media')

    # 17. Protected sections: what a merchant wrote and protected survives every machine writer, word for word and in place.
    campaign = {**landing, 'slug': 'campaign', 'title': {'en-GB': 'Campaign'}, 'status': 'published', 'content': {'blocks': [
        {'id': 'opening', 'kind': 'hero', 'text': {'en-GB': 'Generated headline'}},
        {'id': 'usp', 'kind': 'text', 'text': {'en-GB': 'Free returns'}},
        {'id': 'story', 'kind': 'text', 'text': {'en-GB': 'Our workshop'}},
        {'id': 'offers', 'kind': 'products', 'products': ['mug'], 'productMode': 'selected'}]}}
    call('/api/apps/site_builder/actions/save_page', {'id': 'campaign', 'revision': 0, 'fields': campaign}, private)
    now = lambda: page(private, 'campaign')
    blocks = lambda: now()['content']['blocks']
    block = lambda id: next(b for b in blocks() if b['id'] == id)
    def on_campaign(list_, status=200):
        return call('/api/merchant/site/commands', {'id': 'campaign', 'revision': now()['revision'], 'commands': list_}, private, status)
    on_campaign([
        {'op': 'setText', 'target': 'opening', 'language': 'en-GB', 'value': 'Written by hand'},
        {'op': 'setStyle', 'target': 'opening', 'breakpoint': 'base', 'style': {'tone': 'accent', 'align': 'center'}},
        {'op': 'setProtected', 'target': 'opening', 'protected': True},
        {'op': 'setProtected', 'target': 'story', 'protected': True}])
    opening, story = block('opening'), block('story')
    assert opening['protected'] is True and opening['text']['en-GB'] == 'Written by hand' and 'protected' not in block('usp')

    def alternative(summary, list_, theme=None):
        return {'summary': summary, 'content_json': json.dumps({'blocks': list_}), 'theme_json': json.dumps(theme or {'accent': '#112233'})}
    text = lambda id, value, **more: {'id': id, 'kind': 'text', 'text': {'en-GB': value}, **more}
    rewritten = [text('fresh', 'New promise'), text('usp', 'Returns within a year'), text('opening', 'Model headline'), text('closing', 'Join us', protected=True)]
    wrapped = [{'id': 'pair', 'kind': 'columns', 'text': {}, 'cells': [{'id': 'left', 'blocks': [text('story', 'Shorter story')]}, {'id': 'right', 'blocks': [text('fresh', 'New')]}]}]
    def regenerate(selected='', status=200, **scope):
        state['mode'] = 'regenerate'
        state['reply'] = {'interpretation': 'A new design', 'variants': [alternative('Rewritten', rewritten), alternative('Wrapped', wrapped)]}
        return call('/api/merchant/site/plan', {'id': 'campaign', 'revision': now()['revision'], 'instruction': 'Redesign the whole page', 'selected': selected,
                                                'style': True, 'structure': True, 'content': True, **scope}, private, status)
    plan = regenerate()
    assert 'Protected sections (return them unchanged and in place): ["opening", "story"]' in seen[-1]['messages'][-1]['content']
    # The model changed and moved the opening, dropped the story, or put it into a column: the reply names both.
    assert [v['protected'] for v in plan['variants']] == [['opening', 'story']] * 2, plan['variants']
    order = lambda list_: [b['id'] for b in list_]
    assert order(plan['variants'][1]['fields']['content']['blocks']) == ['opening', 'pair', 'story']
    assert order(plan['variants'][1]['fields']['content']['blocks'][1]['cells'][0]['blocks']) == [], 'no second copy inside the column'
    call('/api/merchant/site/apply', {'taskId': plan['variants'][0]['taskId'], 'approve': True}, private)
    assert order(blocks()) == ['opening', 'fresh', 'story', 'usp', 'closing'], order(blocks())
    assert block('opening') == opening and block('story') == story, 'protected sections are byte-equal after regeneration'
    assert block('usp')['text']['en-GB'] == 'Returns within a year' and now()['theme']['accent'] == '#112233', 'the rest of the page is the new design'
    assert 'protected' not in block('closing'), 'a model cannot protect a section'
    # A request about a protected section alone never reaches the model.
    calls = len(seen)
    assert 'protected' in json.dumps(regenerate('story', 409))
    call('/api/merchant/site/edit', {'id': 'campaign', 'revision': now()['revision'], 'instruction': 'Shorter', 'selection': ['opening', 'story']}, private, 409)
    assert len(seen) == calls
    print('PASS whole-page regeneration: protected sections keep content, style and place; changed, moved, dropped and nested ones are restored and named')

    # An external coding agent returns whole page fields through the same review.
    returned = now()
    returned['content']['blocks'] = [text('opening', 'Agent headline'), text('usp', 'Agent promise')]
    proposal = call('/api/merchant/site/propose', {'id': 'campaign', 'revision': returned['revision'], 'instruction': 'Rewrite', 'summary': 'Agent rewrite',
                                                   'fields': {'content': returned['content'], 'theme': returned['theme']}}, private)
    assert proposal['variants'][0]['protected'] == ['opening', 'story']
    assert proposal['variants'][0]['fields']['content']['blocks'][0] == opening
    # Typed agent edits: each command on a protected section is refused by name, the others stay.
    state['mode'] = 'overreach'
    typed = call('/api/merchant/site/edit', {'id': 'campaign', 'revision': now()['revision'], 'instruction': 'Rework the page'}, private)
    assert [c['target'] for c in typed['changes']] == ['usp'], typed
    assert [(r['code'], r['field']) for r in typed['refused']] == [('protectedSection', n) for n in ('opening', 'story', 'story', 'opening', 'opening')], typed['refused']
    # MCP callers write without a review step, so a change to a protected section is refused as a whole.
    def tool(name, arguments):
        return call('/mcp', {'jsonrpc': '2.0', 'id': 9, 'method': 'tools/call', 'params': {'name': name, 'arguments': arguments}}, private)
    revision = now()['revision']
    for list_ in ([{'op': 'setText', 'target': 'opening', 'language': 'en-GB', 'value': 'MCP headline'}], [{'op': 'setProtected', 'target': 'opening', 'protected': False}]):
        answer = tool('merchant.site.commands', {'id': 'campaign', 'revision': revision, 'commands': list_})
        assert 'protectedSection opening' in json.dumps(answer), answer
    raw = {k: v for k, v in now().items() if k not in ('id', 'revision')}
    changed = copy.deepcopy(raw)
    changed['content']['blocks'][0]['text']['en-GB'] = 'MCP headline'
    answer = tool('app.site_builder.save_page', {'id': 'campaign', 'revision': revision, 'fields': changed})
    assert 'Only a person may change protected parts of this record: opening' in json.dumps(answer), answer
    # An integration key over plain HTTP is other software too, not the merchant.
    key = call('/api/workspace/integrations', {'name': 'Content sync', 'permissions': ['channels.read', 'channels.manage', 'assistant.use', 'apps.read'], 'expiresInDays': 1}, live)
    sync = {'x-tenant': stage, 'Authorization': 'Bearer ' + key['key']}
    call('/api/apps/site_builder/actions/save_page', {'id': 'campaign', 'revision': revision, 'fields': changed}, sync, 409)
    call('/api/merchant/site/commands', {'id': 'campaign', 'revision': revision, 'commands': [{'op': 'removeSection', 'target': 'opening'}]}, sync, 400)
    print('PASS coding agents, typed agent edits and MCP writers: protected sections refused or restored by name, page unchanged')
    assert now()['revision'] == revision
    # The general Studio assistant proposes ordinary page saves; its proposal already carries the protected sections.
    state['mode'], state['reply'] = 'assistant', {'id': 'campaign', 'fields': changed}
    preview = call('/api/agent/plan', {'instruction': 'Rewrite the campaign page headline'}, private)
    bound = json.loads(preview['preview']['proposal']['app_action']['arguments_json'])
    assert bound['revision'] == revision and bound['fields']['content']['blocks'][0] == opening, bound
    print('PASS general assistant: a proposed page save is bound with the protected sections as the merchant saved them')

    # People keep full control: edit, move and lift the protection; without it the same regeneration changes the section.
    on_campaign([{'op': 'setText', 'target': 'story', 'language': 'en-GB', 'value': 'Our workshop in Leipzig'}, {'op': 'moveSection', 'target': 'story', 'to': 4}])
    assert order(blocks())[4] == 'story' and block('story')['protected'] is True
    on_campaign([{'op': 'setProtected', 'target': 'opening', 'protected': False}])
    plan = regenerate()
    assert [v['protected'] for v in plan['variants']] == [['story']] * 2
    call('/api/merchant/site/apply', {'taskId': plan['variants'][0]['taskId'], 'approve': True}, private)
    assert block('opening')['text']['en-GB'] == 'Model headline', 'control: only the protection held the headline'
    assert order(blocks()) == ['fresh', 'usp', 'opening', 'closing', 'story'] and block('story')['text']['en-GB'] == 'Our workshop in Leipzig'
    print('PASS people edit, move and release protected sections; a released section follows the next regeneration')

    # 18. Offer sections: the shop's own published models and pools reach the private sandbox, its reservations do not;
    # what the palette writes for each commitment is a page the server accepts, and an empty reference is not.
    composed = {'rootId': 'studio-day', 'versionReq': '=1.0.0', 'definitions': [], 'composeProfiles': [
        {'id': 'booking-capacity', 'version': '1.0.0', 'resources': [{'lineId': 'capacity-slot', 'resourceKey': 'studio-room'}], 'products': {'capacity-slot': 'mug'}}]}
    reviewed = call('/api/merchant/commerce/models/compile', {**composed, 'previewOnly': True}, live)['reviewedDigest']
    call('/api/merchant/commerce/models/compile', {**composed, 'reviewedDigest': reviewed}, live)
    call('/api/merchant/commerce/capacity/pools', {'resourceKey': 'studio-room', 'totalCapacity': 3, 'unit': 'room'}, live)
    call('/api/merchant/commerce/capacity/reserve', {'id': 'live-booking', 'resourceKey': 'studio-room', 'startsAt': 100, 'endsAt': 200, 'quantity': 1}, live)
    offers = headers(owner, call('/api/environments', {'name': 'Offer pages'}, live)['id'])
    published = {m['id']: m for m in call('/store-api/commerce/models', h=offers)['models']}
    assert published['studio-day']['source'] == 'custom', published.get('studio-day')
    assert [(line['lineId'], line['resourceKey']) for line in published['studio-day']['offerPlan']['lines']] == [('booking-capacity:capacity-slot', 'studio-room')]
    seen_pool = call('/store-api/commerce/capacity/studio-room', h=offers)
    assert seen_pool['pool']['totalCapacity'] == 3 and seen_pool['allocations'] == [], seen_pool
    assert len(call('/store-api/commerce/capacity/studio-room', h=live)['allocations']) == 1
    call('/api/apps', consent({'builtIn': 'site_builder'}), offers)
    cases = json.loads((ROOT / 'extensions/apps/site-builder/tests/offer-sections.json').read_text())
    declared = {(m['id'], line['lineId'], line['commitment']) for m in published.values() for line in m['offerPlan']['lines']}
    assert {(c['modelId'], c['lineId'], c['commitment']) for c in cases} <= declared, (cases, declared)
    assert {c['commitment'] for c in cases} == {commitment for _, _, commitment in declared}, 'every commitment of the server has a saved page'

    def offer_page(id, parts, status=200):
        content = {'blocks': [{'id': f's{i}', 'kind': 'part', 'text': {'en-GB': 'Offer'}, 'part': part} for i, part in enumerate(parts)]}
        return call('/api/apps/site_builder/actions/save_page', {'id': id, 'revision': 0, 'fields': {
            **fields, 'slug': id, 'kind': 'page', 'status': 'draft', 'content': content}}, offers, status)
    for case in cases:
        id = case['commitment'].replace('_', '-')
        assert offer_page(id, case['sections'])['revision'] == 1
        saved = [b['part'] for b in page(offers, id)['content']['blocks']]
        assert [(p['id'], p['config']) for p in saved] == [(p['id'], p['config']) for p in case['sections']], (saved, case)
    for part in ('offer-bundle', 'capacity-slot'):
        assert 'part.config' in json.dumps(offer_page('empty', [{'id': part, 'version': 1, 'config': {}}], 400)), part
    print('PASS offer sections: one saved page per commitment type from the real models, empty references refused, sandbox shows the published offers without live reservations')
finally:
    stop(process)
    log.close()
    model.shutdown()
