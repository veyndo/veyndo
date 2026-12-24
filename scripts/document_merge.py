#!/usr/bin/env python3
"""A person's edits and an AI proposal meet on the real Rust/PostgreSQL server (synthetic model): pages, the unsaved draft, flows, rules and
promotions are merged by the server, one-sided changes survive on both sides, the same place waits for the person with both values, protected
sections stay, price terms are never merged silently, and a changed document without its starting version is refused."""
import copy, json, os, socket, subprocess, threading, time, urllib.error, urllib.request, uuid
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from testing.app_approval import consent
from testing.database import psql, target
from testing.native_tools import response as native_response
from testing.runtime import ROOT, serve, stop

# `proposal` is the model's next answer; `meanwhile` runs once while the model is still writing it; `reads` are the tool calls it makes first.
state = {'proposal': None, 'meanwhile': None, 'reads': []}
seen = []


class Model(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_POST(self):
        value = json.loads(self.rfile.read(int(self.headers['Content-Length'])))
        if self.path == '/api/embed':
            out = {'embeddings': [[1.0] + [0.0] * 1023 for _ in value['input']]}
        elif value.get('tools'):
            calls, state['reads'] = state['reads'], []
            out = native_response(value, {'tool_calls': calls}, 'ollama')
        else:
            seen.append(value)
            meanwhile, state['meanwhile'] = state['meanwhile'], None
            if meanwhile:
                meanwhile()
            out = {'message': {'role': 'assistant', 'content': json.dumps(state['proposal'])}, 'done': True, 'done_reason': 'stop'}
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
log = (ROOT / 'artifacts/document-merge.log').open('w')
process = serve(env, base, log)


def call(path, body=None, h=None, status=200, method=None):
    request = urllib.request.Request(base + path, data=None if body is None else json.dumps(body).encode(),
                                     headers={'Content-Type': 'application/json', **(h or {})}, method=method)
    try:
        with urllib.request.urlopen(request, timeout=60) as response:
            code, result = response.status, json.load(response)
    except urllib.error.HTTPError as error:
        code, result = error.code, json.load(error)
    assert code in (status if isinstance(status, tuple) else (status,)), (path, code, status, json.dumps(result)[:3000])
    return result


tag = uuid.uuid4().hex[:10]
owner = call('/api/auth/register', {'workspaceId': 'merge-' + tag, 'workspaceName': 'Merge', 'name': 'Merge',
                                    'email': f'merge-{tag}@example.test', 'password': 'Synthetic-workspace-2026!'})
live = {'x-tenant': owner['workspace'], 'Authorization': 'Bearer ' + owner['token']}
public = {'x-tenant': owner['workspace']}
stage = call('/api/environments', {'name': 'Merged edits'}, live)['id']
private = {**live, 'x-tenant': stage}
LANGUAGE = 'en-GB'
section = lambda id, value, kind='text', **more: {'id': id, 'kind': kind, 'text': {LANGUAGE: value}, **more}
merge_of = lambda task, body=None, status=200: call(f'/api/agent/tasks/{task}/merge', body or {}, private, status)['documents' if status == 200 else 'errors']
tool = lambda name, **arguments: {'name': name, 'arguments_json': json.dumps(arguments)}
queue = lambda task: next(t for t in call('/api/agent/tasks', h=private)['tasks'] if t['id'] == task)


def forget_start(task, place):
    """The stored proposal as one that carries no starting version."""
    done = subprocess.run(psql(*target(), '-qAt', '-v', 'ON_ERROR_STOP=1'), text=True, capture_output=True,
                          input=f"UPDATE tasks SET proposal=proposal #- '{{proposal,{place},base}}' WHERE id='{task}' AND proposal #> '{{proposal,{place},base}}' IS NOT NULL RETURNING id")
    assert done.stdout.strip() == task, (done.stdout, done.stderr)


def refused(answer):
    """The documents a refusal names; the refusal itself says that a person decides."""
    problem = answer['errors'][0]
    assert problem['kind'] == 'merge_conflict' and not problem.get('retryable'), problem
    assert all('document' not in d for d in problem['documents']), 'a refusal carries the open places, not the whole document'
    return problem['documents']


def decide(document, **sides):
    """Decisions for one document; the pointer's last part names the place."""
    pointers = [c['pointer'] for c in document['conflicts']]
    return {document['key']: {'revision': document['revision'],
                              'decisions': {next(p for p in pointers if p.split('/')[-1] == name.replace('_', '-')): side for name, side in sides.items()}}}


# --- Pages: whole designs, the Studio assistant and an external agent ---------------------------------------------------
def page(id='home'):
    return next(p for p in call('/api/apps/site_builder/actions/editor_pages', {}, private)['elements'] if p['id'] == id)


# The built-in controls of each commerce page, as the server and the designer read them.
LAYOUTS = json.loads((ROOT / 'extensions/apps/site-builder/commerce-layouts.json').read_text())
blocks = lambda id='home': {b['id']: b for b in page(id)['content']['blocks']}
fields_of = lambda value: {k: v for k, v in value.items() if k not in ('id', 'revision')}


def person(*commands, id='home'):
    """What a person changes in the designer: typed commands on the newest saved revision."""
    return call('/api/merchant/site/commands', {'id': id, 'revision': page(id)['revision'], 'commands': list(commands)}, private)


def text(target, value):
    return {'op': 'setText', 'target': target, 'language': LANGUAGE, 'value': value}


def design(sections, theme, id='home', kept=(), status=200):
    """The task of a proposed whole design (a provider always returns two alternatives; the other one is not used). `kept` are
    sections every alternative needs."""
    state['proposal'] = {'interpretation': 'A fresher page', 'variants': [
        {'summary': summary, 'content_json': json.dumps({'blocks': b}), 'theme_json': json.dumps(t)}
        for summary, b, t in (('Asked for', sections, theme), ('Other', [section('other', 'Another idea'), *kept], {}))]}
    plan = call('/api/merchant/site/plan', {'id': id, 'revision': page(id)['revision'], 'instruction': 'Fresher', 'selected': '', 'style': True,
                                            'structure': True, 'content': True}, private, status)
    return plan['variants'][0]['taskId'] if status == 200 else plan


def pages():
    call('/api/apps', consent({'builtIn': 'site_builder'}), private)
    start = {'channel': 'default', 'slug': 'home', 'title': {LANGUAGE: 'Shop'}, 'kind': 'landing', 'status': 'published', 'starts_at': None,
             'content': {'blocks': [section('hero', 'Generated heading', 'hero'), section('story', 'Our story'), section('usp', 'Free returns')]},
             'theme': {}, 'seo': None, 'author': None, 'category': None}
    call('/api/apps/site_builder/actions/save_page', {'id': 'home', 'revision': 0, 'fields': start}, private)

    # 1. Both sides changed different places: the person's heading and the model's design are both on the page.
    task = design([section('hero', 'Generated heading', 'hero'), section('story', 'A shorter story'), section('usp', 'Free returns'), section('new', 'New section')], {'accent': '#112233'})
    stored = json.dumps(queue(task))
    assert '"base"' not in stored, 'the starting version stays with the server'
    assert merge_of(task)[0]['revision'] == merge_of(task)[0]['started'] == 1
    person(text('hero', 'Written by a person'), {'op': 'setTheme', 'token': 'columns', 'value': 2})
    met = merge_of(task)[0]
    assert (met['kind'], met['id'], met['started'], met['revision'], met['open'], met['conflicts']) == ('page', 'home', 1, 2, False, []), met
    assert met['document']['content']['blocks'][0]['text'] == {LANGUAGE: 'Written by a person'} and page()['revision'] == 2, 'a review writes nothing'
    done = call('/api/merchant/site/apply', {'taskId': task, 'approve': True}, private)
    assert done['applied'] and [(d['key'], d['started'], d['revision']) for d in done['merged']] == [('app', 1, 2)], done
    now = page()
    assert [b['id'] for b in now['content']['blocks']] == ['hero', 'story', 'usp', 'new'] and now['revision'] == 3
    assert blocks()['hero']['text'] == {LANGUAGE: 'Written by a person'} and blocks()['story']['text'] == {LANGUAGE: 'A shorter story'}
    assert now['theme']['accent'] == '#112233' and now['theme']['columns'] == 2
    print('PASS page: a heading and a style a person changed after the proposal stay beside the proposed design', flush=True)

    # 2. The same place: nothing is saved until the person decided on this very revision; other software cannot decide.
    task = design([section('hero', 'Model heading', 'hero'), section('story', 'Model story'), section('usp', 'Returns in a year'), section('new', 'New section')], {'accent': '#112233'})
    person(text('hero', 'Second thought'), text('story', 'Told by a person'))
    approve = lambda merge=None, h=private, status=200: call('/api/merchant/site/apply', {'taskId': task, 'approve': True, **({'merge': merge} if merge else {})}, h, status)
    waiting = refused(approve(status=409))[0]
    assert [(c['pointer'], c['human'], c['ai'], c['accepted']) for c in waiting['conflicts']] == [
        ('/content/blocks/hero/text/en-GB', 'Second thought', 'Model heading', False),
        ('/content/blocks/story/text/en-GB', 'Told by a person', 'Model story', False)], waiting['conflicts']
    pointers = {c['pointer'].split('/')[3]: c['pointer'] for c in waiting['conflicts']}
    choice = lambda revision, **sides: {'app': {'revision': revision, 'decisions': {pointers[name]: side for name, side in sides.items()}}}
    assert page()['revision'] == waiting['revision'] == 4 and blocks()['usp']['text'] == {LANGUAGE: 'Free returns'}, 'nothing was saved'
    # One of two places is still open; decisions for an older revision or with an unknown side do not count.
    assert refused(approve(choice(4, hero='ai'), status=409))[0]['conflicts'][0]['accepted'] is True
    refused(approve(choice(3, hero='ai', story='mine'), status=409))
    approve(choice(4, hero='both', story='mine'), status=400)
    key = call('/api/workspace/integrations', {'name': 'Agent', 'permissions': ['channels.read', 'channels.manage', 'assistant.use', 'apps.read', 'apps.manage', 'catalog.write'], 'expiresInDays': 1}, live)
    software = {'x-tenant': stage, 'Authorization': 'Bearer ' + key['key']}
    approve(choice(4, hero='ai', story='ai'), software, 403)
    # The person saves once more: the decision is asked again for what the page is now.
    person(text('hero', 'Third thought'))
    again = refused(approve(choice(4, hero='ai', story='mine'), status=409))[0]
    assert again['revision'] == 5 and again['conflicts'][0]['human'] == 'Third thought'
    done = approve(choice(5, hero='ai', story='mine'))
    assert {k: b['text'][LANGUAGE] for k, b in blocks().items()} == {'hero': 'Model heading', 'story': 'Told by a person', 'usp': 'Returns in a year', 'new': 'New section'}
    assert [c['accepted'] for c in done['merged'][0]['conflicts']] == [True, False]
    print('PASS page: the same place waits with both values; only a person decides, only on the current revision, and every place', flush=True)

    # 3. A section the person protects after the proposal stays as it is, without a question.
    task = design([section('hero', 'Louder heading', 'hero'), section('story', 'Louder story')], {'accent': '#445566'})
    kept = blocks()['story']
    person({'op': 'setProtected', 'target': 'story', 'protected': True})
    met = merge_of(task)[0]
    assert met['protected'] == ['story'] and not met['open'], met
    done = call('/api/merchant/site/apply', {'taskId': task, 'approve': True}, private)
    assert done['merged'][0]['protected'] == ['story']
    assert blocks()['story'] == {**kept, 'protected': True} and blocks()['hero']['text'] == {LANGUAGE: 'Louder heading'} and 'usp' not in blocks()
    print('PASS page: a section protected after the proposal stays word for word and is named', flush=True)

    # 4. The page changes while the model still writes: the answer is kept and merged, for a whole design and for typed edits.
    state['meanwhile'] = lambda: person(text('hero', 'Typed while waiting'))
    task = design([section('hero', 'Louder heading', 'hero'), section('story', kept['text'][LANGUAGE]), section('late', 'Late idea')], {'accent': '#778899'})
    met = merge_of(task)[0]
    assert met['started'] == met['revision'] - 1 and met['conflicts'] == [], met
    call('/api/merchant/site/apply', {'taskId': task, 'approve': True}, private)
    assert blocks()['hero']['text'] == {LANGUAGE: 'Typed while waiting'} and blocks()['late']['text'] == {LANGUAGE: 'Late idea'}
    state['proposal'] = {'summary': 'Shorter', 'changes': [{'command': text('late', 'Later idea'), 'reason': 'Shorter'}]}
    state['meanwhile'] = lambda: person(text('hero', 'Typed again'))
    edit = call('/api/merchant/site/edit', {'id': 'home', 'revision': page()['revision'], 'instruction': 'Shorter', 'selection': ['late']}, private)
    call('/api/merchant/site/apply', {'taskId': edit['taskId'], 'approve': True}, private)
    assert (blocks()['hero']['text'][LANGUAGE], blocks()['late']['text'][LANGUAGE]) == ('Typed again', 'Later idea')
    print('PASS page: an edit made while the model answers neither loses the answer nor the edit', flush=True)

    # 5. The Studio assistant read the page before a person changed it: its save is bound to what it read, whatever revision it claims.
    read = page()
    wanted = copy.deepcopy(fields_of(read))
    next(b for b in wanted['content']['blocks'] if b['id'] == 'late')['text'][LANGUAGE] = 'From the assistant'
    state['proposal'] = {'summary': 'Rewrite', 'changes': [], 'app_action': {'app': 'site_builder', 'action': 'save_page', 'arguments_json': json.dumps({'id': 'home', 'revision': read['revision'] + 1, 'fields': wanted})}}
    state['meanwhile'] = lambda: person(text('hero', 'Changed while it read'))
    chat = call('/api/agent/plan', {'instruction': 'Rewrite the late idea on the home page'}, private)
    bound = json.loads(chat['preview']['proposal']['app_action']['arguments_json'])
    assert bound['revision'] == read['revision'] and '"base"' not in json.dumps(chat), bound['revision']
    assert merge_of(chat['taskId'])[0]['conflicts'] == []
    done = call(f"/api/agent/tasks/{chat['taskId']}/apply", {'approve': True}, private)
    assert [d['key'] for d in done['merged']] == ['app']
    assert (blocks()['hero']['text'][LANGUAGE], blocks()['late']['text'][LANGUAGE]) == ('Changed while it read', 'From the assistant')
    print('PASS AI workspace: a proposed page save is merged with the edit made after the assistant read the page', flush=True)

    # The planning context shows the first pages only. Another one is bound to what the assistant's own read showed; a page it never saw is refused.
    given = {**fields_of(page()), 'content': {'blocks': [section('hero', 'Generated heading', 'hero'), section('story', 'Our story')]}}
    for n in range(14):
        call('/api/apps/site_builder/actions/save_page', {'id': f'more-{n:02d}', 'revision': 0, 'fields': {**given, 'slug': f'more-{n:02d}'}}, private)
    call('/api/apps/site_builder/actions/save_page', {'id': 'zz-last', 'revision': 0, 'fields': {**given, 'slug': 'zz-last'}}, private)
    for read in (tool('app.site_builder.editor_pages', filter={'slug': 'zz-last'}, limit=1),
                 tool('merchant.apps.read', app='site_builder', action='editor_pages', arguments={'filter': {'slug': 'zz-last'}, 'limit': 1})):
        before, wanted = page('zz-last')['revision'], fields_of(page('zz-last'))
        wanted['content']['blocks'][1]['text'][LANGUAGE] = f'Rewritten after {read["name"]}'
        state['proposal']['app_action']['arguments_json'] = json.dumps({'id': 'zz-last', 'revision': before + 1, 'fields': wanted})
        state['reads'] = [read]
        state['meanwhile'] = lambda: person(text('hero', f'Changed after {read["name"]}'), id='zz-last')
        chat = call('/api/agent/plan', {'instruction': 'Rewrite the story on the last page'}, private)
        assert json.loads(chat['preview']['proposal']['app_action']['arguments_json'])['revision'] == before, 'bound to the version the read showed'
        call(f"/api/agent/tasks/{chat['taskId']}/apply", {'approve': True}, private)
        assert (blocks('zz-last')['hero']['text'][LANGUAGE], blocks('zz-last')['story']['text'][LANGUAGE]) == (f'Changed after {read["name"]}', f'Rewritten after {read["name"]}')
    now = page('zz-last')
    problem = call('/api/agent/plan', {'instruction': 'Rewrite the story on the last page'}, private, 400)['errors'][0]
    assert 'read it before proposing a change' in problem['detail'] and page('zz-last') == now, problem
    print('PASS AI workspace: a page outside the planning context is bound to what the assistant read, and one it never saw is refused', flush=True)

    # The person moved a section into a column, the AI rewrote it where it was. Its version needs the whole content, which is asked once.
    task = design([*[b for b in page()['content']['blocks'] if b['id'] != 'late'], section('late', 'Rewritten where it was')], page()['theme'])
    now = fields_of(page())
    late = next(b for b in now['content']['blocks'] if b['id'] == 'late')
    now['content']['blocks'] = [b for b in now['content']['blocks'] if b['id'] != 'late'] + [
        {'id': 'pair', 'kind': 'columns', 'text': {}, 'cells': [{'id': 'left', 'blocks': [late]}, {'id': 'right', 'blocks': []}]}]
    call('/api/apps/site_builder/actions/save_page', {'id': 'home', 'revision': page()['revision'], 'fields': now}, private)
    asked, merge = [], None
    while len(asked) < 3 and merge_of(task, {'merge': merge} if merge else None)[0]['open']:
        waiting = refused(call('/api/merchant/site/apply', {'taskId': task, 'approve': True, **({'merge': merge} if merge else {})}, private, 409))[0]
        asked.append([c['pointer'] for c in waiting['conflicts']])
        merge = {waiting['key']: {'revision': waiting['revision'], 'decisions': {pointer: 'ai' for pointer in asked[-1]}}}
    assert asked == [['/content/blocks/late'], ['/content']], asked
    call('/api/merchant/site/apply', {'taskId': task, 'approve': True, 'merge': merge}, private)
    assert 'pair' not in blocks() and blocks()['late']['text'][LANGUAGE] == 'Rewritten where it was'
    print('PASS page: a chosen section that does not fit the page is decided once with the content around it', flush=True)

    # 6. An external agent answers for the version it was given; once that version is gone, and for a plain stale save, the page is refused, never overwritten.
    given = page()
    answer = {'id': 'home', 'revision': given['revision'], 'instruction': 'Rewrite', 'summary': 'External',
              'fields': {'content': {'blocks': [b if b['id'] != 'late' else section('late', 'External idea') for b in given['content']['blocks']]}, 'theme': given['theme']}}
    person(text('hero', 'After the export'))
    external = call('/api/merchant/site/propose', answer, private)['variants'][0]['taskId']
    call('/api/merchant/site/apply', {'taskId': external, 'approve': True}, private)
    assert (blocks()['hero']['text'][LANGUAGE], blocks()['late']['text'][LANGUAGE]) == ('After the export', 'External idea')
    for n in range(21):
        person(text('hero', f'Draft {n}'))
    before = page()
    call('/api/merchant/site/propose', answer, private, 409)
    call('/api/apps/site_builder/actions/save_page', {'id': 'home', 'revision': given['revision'], 'fields': fields_of(given)}, private, 409)
    # A stored proposal that carries no starting version cannot be merged either.
    task = design([section('hero', 'Without a start', 'hero')], {})
    forget_start(task, 'app_action')
    person(text('hero', 'Last word'))
    for path, body in ((f'/api/agent/tasks/{task}/merge', {}), ('/api/merchant/site/apply', {'taskId': task, 'approve': True})):
        problem = call(path, body, private, 409)['errors'][0]
        assert problem['kind'] == 'revision_conflict' and problem['currentRevision'] == page()['revision'], problem
    assert blocks()['hero']['text'] == {LANGUAGE: 'Last word'} and before['revision'] < page()['revision']
    print('PASS page: without the version a proposal started from a changed page is refused', flush=True)


def surfaces():
    """Account, portals, offer pages, counter and staff view are page documents too: each keeps what a person changed and all of its
    built-in controls when a design proposed before is accepted."""
    part = {'id': 'mine', 'kind': 'part', 'part': {'id': 'record-list', 'version': 1, 'config': {'recordKind': 'rentals'}}}
    for kind, controls in LAYOUTS.items():
        id, native = f'surface-{kind}', [{'id': control, 'kind': 'native'} for control in controls]
        start = {'channel': 'default', 'slug': f'layout-{kind}', 'title': {LANGUAGE: kind.title()}, 'kind': 'page', 'status': 'published', 'starts_at': None,
                 'content': {'blocks': [section('welcome', 'Welcome'), *native, part]}, 'theme': {}, 'seo': None, 'author': None, 'category': None}
        call('/api/apps/site_builder/actions/save_page', {'id': id, 'revision': 0, 'fields': start}, private)
        # The model puts its new section first and the part before the controls; the person meanwhile writes a heading and turns the part to payouts.
        task = design([section('news', 'New this week'), section('welcome', 'Welcome'), part, *native], {'accent': '#224466'}, id, native)
        person(text('welcome', 'Written by a person'), {'op': 'setPart', 'target': 'mine', 'config': {'recordKind': 'payouts'}}, id=id)
        done = call('/api/merchant/site/apply', {'taskId': task, 'approve': True}, private)
        assert done['applied'] and done['merged'][0]['conflicts'] == [], (kind, done)
        now = blocks(id)
        assert list(now) == ['news', 'welcome', 'mine', *controls], (kind, list(now))
        assert now['welcome']['text'] == {LANGUAGE: 'Written by a person'} and now['mine']['part']['config'] == {'recordKind': 'payouts'}, (kind, now)
        assert [b['id'] for b in page(id)['content']['blocks'] if b['kind'] == 'native'] == controls and page(id)['theme']['accent'] == '#224466', kind
        # A design without a control of the surface is no design of it, and nothing changes.
        before = page(id)
        design([section('news', 'New this week'), *native[1:], section('last', 'Last')] if native[1:] else [section('news', 'New'), {'id': 'foreign', 'kind': 'native'}],
               {}, id, status=(400, 422, 502))
        assert page(id) == before, kind
    print(f'PASS surfaces: {len(LAYOUTS)} page documents keep the heading and part a person changed and every built-in control when an AI design is accepted', flush=True)


def drafts():
    """The unsaved draft of the designer meets a page saved in another tab."""
    base_page = page()
    draft = copy.deepcopy(fields_of(base_page))
    draft['content']['blocks'][1]['text'][LANGUAGE] = 'Unsaved story'
    draft['theme']['accent'] = '#010203'
    person({'op': 'setTheme', 'token': 'columns', 'value': 4})
    asked = {'id': 'home', 'base': {'revision': base_page['revision'], 'fields': fields_of(base_page)}, 'fields': draft}
    merge = lambda body, h=private, status=200: call('/api/merchant/site/merge', body, h, status)
    met = merge(asked)
    assert not met['open'] and met['document']['theme']['columns'] == 4 and met['document']['theme']['accent'] == '#010203', met
    assert met['document']['content']['blocks'][1]['text'][LANGUAGE] == 'Unsaved story'
    merge({k: v for k, v in asked.items() if k != 'base'}, status=400)
    person({'op': 'setTheme', 'token': 'accent', 'value': '#0a0b0c'})
    met = merge(asked)
    assert met['open'] and [(c['pointer'], c['human'], c['ai']) for c in met['conflicts']] == [('/theme/accent', '#0a0b0c', '#010203')], met
    settled = merge({**asked, 'merge': {'draft': {'revision': met['revision'], 'decisions': {'/theme/accent': 'ai'}}}})
    assert not settled['open'] and settled['document']['theme']['accent'] == '#010203'
    assert page()['theme']['accent'] == '#0a0b0c', 'the merge writes nothing; the person saves its result'
    saved = call('/api/apps/site_builder/actions/save_page', {'id': 'home', 'revision': settled['revision'], 'fields': settled['document']}, private)
    assert saved['revision'] == settled['revision'] + 1
    print('PASS draft: an unsaved draft is merged with the page saved elsewhere; the same place asks which value stays', flush=True)


def publish():
    diff = call('/api/environments/' + stage + '/diff', h=live)['changes']
    chosen = [{'key': c['key'], 'digest': c['digest']} for c in diff if c['key'] in ('app:site_builder', 'appdata:site_builder:pages:home')]
    call('/api/environments/' + stage + '/release', {'approve': True, 'selections': chosen}, live)
    shown = call('/store-api/apps/site_builder/actions/pages', {}, public)['elements'][0]
    assert shown['content']['blocks'][0]['text'][LANGUAGE] == 'Last word' and shown['theme']['accent'] == '#010203', shown
    print('PASS publication: the released page carries the merged result', flush=True)


# --- Flows, rules and promotions as steps of reviewed work ---------------------------------------------------------------
names = lambda value: {'en-GB': value, 'de-DE': value + ' (de)', 'es-ES': value + ' (es)', 'fr-FR': value + ' (fr)'}


def definition(kind, id):
    row = next(r for r in call('/api/automation', h=private)[kind] if r['id'] == id)
    data = row['data'] if 'data' in row else {k: row[k] for k in ('name', 'active', 'condition')}
    return row['revision'], {k: v for k, v in data.items() if k != 'actor'}


def save(kind, id, change=None, status=200, revision=None):
    """A person saves a definition: the current one with `change` applied, or a new one."""
    if callable(change):
        now, data = definition(kind, id)
        data = copy.deepcopy(data)
        change(data)
    else:
        now, data = 0, change
    return call(f'/api/automation/{kind}/{id}', {'revision': now if revision is None else revision, 'data': data}, private, status, 'PUT')


def work(*steps, status='ready', read=True, **only):
    """The assistant reads the definitions, all or `only` one, and proposes reviewed work; the revisions are those it claims."""
    state['reads'] = [tool('automation.list', **only)] if read else []
    state['proposal'] = {'summary': 'Automation work', 'changes': [], 'operations': [
        {'name': 'automation.save', 'label': f'{kind} {id}', 'arguments_json': json.dumps({'kind': kind, 'id': id, 'revision': revision, 'data': data})}
        for kind, id, revision, data in steps]}
    chat = call('/api/agent/chat', {'message': 'Improve the automation'}, private)
    assert chat['run']['state'] == status, chat['run']
    return chat['run']['taskId'], chat


def finished(task):
    for _ in range(150):
        run = call('/api/agent/runs/' + task, h=private)
        if run['state'] not in ('queued', 'running'):
            return run
        time.sleep(.1)
    raise AssertionError(run)


def automation():
    condition = {'type': 'alwaysValid'}
    nodes = lambda seconds, instruction='Thank the customer': [
        {'id': 'wait', 'kind': 'delay', 'seconds': seconds, 'next': 'end'}, {'id': 'end', 'kind': 'stop'}]
    flow = {'name': names('Welcome'), 'active': False, 'event': 'order.placed', 'condition': condition, 'action': 'pipeline',
            'instruction': names('Thank the customer'), 'locale': 'de-DE', 'pipeline': {'entry': 'wait', 'nodes': nodes(60)}}
    save('flows', 'welcome', flow)
    save('rules', 'big_cart', {'name': names('Big cart'), 'active': True, 'condition': {'type': 'cartCartAmount', 'operator': '>=', 'amount': 100}})
    save('promotions', 'spring', {'name': names('Spring'), 'active': False, 'code': 'SPRING', 'kind': 'percentage', 'amount': 10, 'rule': condition,
                                  'exclusive': False, 'priority': 1, 'maxUses': None, 'start': None, 'end': None})

    # 7. Different places of a flow and a rule: both sides are kept when the work runs.
    read = {('flows', 'welcome'): definition('flows', 'welcome'), ('rules', 'big_cart'): definition('rules', 'big_cart')}
    wanted = {k: (r, copy.deepcopy(d)) for k, (r, d) in read.items()}
    wanted['flows', 'welcome'][1]['pipeline']['nodes'][0]['seconds'] = 3600
    wanted['rules', 'big_cart'][1]['condition'] = {'type': 'cartCartAmount', 'operator': '>=', 'amount': 150}
    steps = [(*key, *value) for key, value in wanted.items()]
    task, chat = work(*steps)
    assert '"base"' not in json.dumps(chat) and '"base"' not in json.dumps(queue(task))
    save('flows', 'welcome', lambda d: (d['name'].update({'de-DE': 'Von Hand benannt'}), d['instruction'].update({'en-GB': 'Written by a person'})))
    save('rules', 'big_cart', lambda d: d['name'].update({'en-GB': 'Large basket'}))
    met = {d['key']: d for d in merge_of(task)}
    assert {k: (d['kind'], d['open'], d['conflicts']) for k, d in met.items()} == {'0': ('flow', False, []), '1': ('rule', False, [])}, met
    assert definition('flows', 'welcome')[0] == 2, 'a review writes nothing'
    done = call(f'/api/agent/tasks/{task}/apply', {'approve': True}, private)
    assert done['queued'] and [d['key'] for d in done['merged']] == ['0', '1'], done
    assert finished(task)['state'] == 'ready'
    revision, after = definition('flows', 'welcome')
    assert (revision, after['pipeline']['nodes'][0]['seconds'], after['name']['de-DE'], after['instruction']['en-GB']) == (3, 3600, 'Von Hand benannt', 'Written by a person'), after
    revision, after = definition('rules', 'big_cart')
    assert (revision, after['condition']['amount'], after['name']['en-GB']) == (3, 150, 'Large basket'), after
    print('PASS flow and rule: proposed work is merged with what a person changed since and runs once', flush=True)

    # 8. The same step and the same condition: both documents wait together, then run as decided.
    read = {k: definition(*k) for k in read}
    wanted = {k: (r, copy.deepcopy(d)) for k, (r, d) in read.items()}
    wanted['flows', 'welcome'][1]['pipeline']['nodes'][0]['seconds'] = 7200
    wanted['flows', 'welcome'][1]['name']['fr-FR'] = 'Bienvenue'
    wanted['rules', 'big_cart'][1]['condition']['amount'] = 200
    task, _ = work(*[(*key, *value) for key, value in wanted.items()])
    save('flows', 'welcome', lambda d: d['pipeline']['nodes'][0].update(seconds=30))
    save('rules', 'big_cart', lambda d: d['condition'].update(amount=175))
    waiting = refused(call(f'/api/agent/tasks/{task}/apply', {'approve': True}, private, 409))
    assert [[(c['pointer'], c['human'], c['ai']) for c in d['conflicts']] for d in waiting] == [
        [('/pipeline/nodes/wait/seconds', 30, 7200)],
        [('/condition', {'type': 'cartCartAmount', 'operator': '>=', 'amount': 175.0}, {'type': 'cartCartAmount', 'operator': '>=', 'amount': 200.0})]], waiting
    assert call('/api/agent/runs/' + task, h=private)['state'] == 'ready' and definition('flows', 'welcome')[0] == 4, 'nothing was queued or saved'
    # One document decided leaves the other open.
    assert [d['key'] for d in refused(call(f'/api/agent/tasks/{task}/apply', {'approve': True, 'merge': decide(waiting[0], seconds='ai')}, private, 409))] == ['1']
    call(f'/api/agent/tasks/{task}/apply', {'approve': True, 'merge': {**decide(waiting[0], seconds='ai'), **decide(waiting[1], condition='mine')}}, private)
    assert finished(task)['state'] == 'ready'
    after = definition('flows', 'welcome')[1]
    assert (after['pipeline']['nodes'][0]['seconds'], after['name']['fr-FR']) == (7200, 'Bienvenue')
    assert definition('rules', 'big_cart')[1]['condition']['amount'] == 175
    print('PASS flow and rule: every open document is shown at once and runs with the decision of the person', flush=True)

    # 9. Money: the value and the limit of a discount are one agreement, also when each side changed another part of it.
    revision, data = definition('promotions', 'spring')
    wanted = {**copy.deepcopy(data), 'maxUses': 500, 'priority': 5}
    task, _ = work(('promotions', 'spring', revision, wanted))
    save('promotions', 'spring', lambda d: (d.update(amount=20), d['name'].update({'en-GB': 'Spring offer'})))
    waiting = refused(call(f'/api/agent/tasks/{task}/apply', {'approve': True}, private, 409))[0]
    assert waiting['kind'] == 'promotion' and all(c['terms'] for c in waiting['conflicts']), waiting
    assert 'priority' not in str([c['pointer'] for c in waiting['conflicts']])
    call(f'/api/agent/tasks/{task}/apply', {'approve': True, 'merge': {waiting['key']: {'revision': waiting['revision'],
         'decisions': {c['pointer']: 'mine' for c in waiting['conflicts']}}}}, private)
    assert finished(task)['state'] == 'ready'
    after = definition('promotions', 'spring')[1]
    assert (after['amount'], after.get('maxUses'), after['priority'], after['name']['en-GB']) == (20, None, 5, 'Spring offer'), after
    print('PASS promotion: a discount and its limit are never combined from two sides without a person', flush=True)

    # Two periods that are right by themselves: a campaign that ends before it starts is asked about, not queued.
    save('promotions', 'spring', lambda d: d.update(start='2027-03-01T00:00:00Z', end='2027-05-31T00:00:00Z'))
    revision, data = definition('promotions', 'spring')
    task, _ = work(('promotions', 'spring', revision, {**data, 'end': '2027-04-01T00:00:00Z'}))
    save('promotions', 'spring', lambda d: d.update(start='2027-04-15T00:00:00Z'))
    waiting = refused(call(f'/api/agent/tasks/{task}/apply', {'approve': True}, private, 409))[0]
    assert [(c['pointer'], c['human']['start'], c['ai']['end']) for c in waiting['conflicts']] == [('', '2027-04-15T00:00:00Z', '2027-04-01T00:00:00Z')], waiting
    call(f'/api/agent/tasks/{task}/apply', {'approve': True, 'merge': {waiting['key']: {'revision': waiting['revision'], 'decisions': {'': 'ai'}}}}, private)
    assert finished(task)['state'] == 'ready'
    after = definition('promotions', 'spring')[1]
    assert (after['start'], after['end']) == ('2027-03-01T00:00:00Z', '2027-04-01T00:00:00Z'), after
    print('PASS promotion: periods that do not fit together are one decision about the whole promotion', flush=True)

    # The person saves while the assistant writes. The version it read counts, not the newer one it names.
    revision, data = definition('rules', 'big_cart')
    state['meanwhile'] = lambda: save('rules', 'big_cart', lambda d: d['name'].update({'de-DE': 'Beim Schreiben benannt'}))
    task, chat = work(('rules', 'big_cart', revision + 1, {**data, 'active': False}))
    assert json.loads(chat['run']['preview']['proposal']['operations'][0]['arguments_json'])['revision'] == revision
    call(f'/api/agent/tasks/{task}/apply', {'approve': True}, private)
    assert finished(task)['state'] == 'ready'
    after = definition('rules', 'big_cart')[1]
    assert (after['active'], after['name']['de-DE']) == (False, 'Beim Schreiben benannt'), after
    print('PASS definitions: a proposal starts from the version the assistant read, whatever revision it names', flush=True)

    # A shop with many flows: the whole list does not fit the assistant's view, one flow by its ID does.
    _, welcome = definition('flows', 'welcome')
    for n in range(9):
        save('flows', f'many_{n}', welcome)
    revision, data = definition('flows', 'many_0')
    changed = ('flows', 'many_0', revision, {**data, 'name': names('Renamed by the AI')})
    assert 'automation.list' in work(changed, status='failed')[1]['run']['error']['detail']
    task, _ = work(changed, kind='flows', id='many_0')
    call(f'/api/agent/tasks/{task}/apply', {'approve': True}, private)
    assert finished(task)['state'] == 'ready' and definition('flows', 'many_0')[1]['name'] == names('Renamed by the AI')
    print('PASS definitions: the assistant reads one flow of many by its ID before it changes it', flush=True)

    # 10. What the assistant never read, and what nobody can compare any more, is refused.
    revision, data = definition('rules', 'big_cart')
    for claimed in (0, revision, revision + 1):
        assert work(('rules', 'big_cart', claimed, data), status='failed', read=False)[1]['run']['error']['status'] == 400, claimed
    task, _ = work(('rules', 'big_cart', revision, {**data, 'active': False}))
    forget_start(task, 'operations,0')
    save('rules', 'big_cart', lambda d: d['name'].update({'en-GB': 'Renamed'}))
    problem = call(f'/api/agent/tasks/{task}/apply', {'approve': True}, private, 409)['errors'][0]
    assert problem['kind'] == 'revision_conflict', problem
    save('rules', 'big_cart', data, 409, revision)
    answer = call('/mcp', {'jsonrpc': '2.0', 'id': 1, 'method': 'tools/call', 'params': {'name': 'automation.save', 'arguments': {
        'kind': 'rules', 'id': 'big_cart', 'revision': revision, 'data': data}}}, private)
    assert answer.get('error') or answer['result'].get('isError'), answer
    assert definition('rules', 'big_cart')[1]['name']['en-GB'] == 'Renamed'
    print('PASS definitions: an unread or stale revision without its starting version is refused on every path', flush=True)


try:
    pages()
    surfaces()
    drafts()
    publish()
    automation()
finally:
    stop(process)
    model.shutdown()
    log.close()
