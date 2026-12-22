"""Brings an App Studio build through its five reviews in suites that need a release and test something else.

Four reviews run in the server. The interface review is a measurement of the browser runner; these suites answer it with
a clean recorded one, signed like the runner signs. `testing/app_release_reviews` measures in a real Chromium."""
import hashlib
import hmac
import json
import os
import time
import urllib.error
import urllib.request

KEY_NAME = 'GLASS_QA_SIGNING_KEY'
CLAIM = '/api/developer/runner/claim'
# The recorded runner names itself, so its evidence never looks like a browser.
RUNNER = 'recorded-fixture'


def post(base, path, body, headers, expected=200):
    request = urllib.request.Request(base + path, data=json.dumps(body).encode(),
                                     headers={'Content-Type': 'application/json', **headers})
    try:
        with urllib.request.urlopen(request, timeout=180) as response:
            status, value = response.status, json.load(response)
    except urllib.error.HTTPError as error:
        status, value = error.code, json.load(error)
    assert status == expected, (path, status, value)
    return value


def signed(base, path, tenant, body, expected=200, key=None):
    """Sends a request the way the runner does: the signature covers time, shop, path and body."""
    raw, now = json.dumps(body), int(time.time())
    text = f'{now}.{tenant}.{path}.{hashlib.sha256(raw.encode()).hexdigest()}'
    mac = hmac.new((key or os.environ[KEY_NAME]).encode(), text.encode(), hashlib.sha256).hexdigest()
    headers = {'x-glass-runner-signature': f't={now},v1={mac}', **({'x-tenant': tenant} if tenant else {})}
    return post(base, path, json.loads(raw), headers, expected)


def clean_pages(surfaces, work):
    """A page without a finding for every view, language and size."""
    return [{'surface': surface, 'locale': locale, 'width': width, 'language': locale, 'texts': 1, 'errors': [],
             'overflow': [], 'overlapping': [], 'violations': [], 'keyboard': [], 'controls': 1,
             'screenshotSha256': hashlib.sha256(f'{surface}{locale}{width}'.encode()).hexdigest()}
            for surface in surfaces for locale in work['locales'] for width in work['widths']]


def claimed(base, tenant, key=None):
    return signed(base, CLAIM, '', {'runnerId': RUNNER, 'tenant': tenant}, key=key)['work']


def finish(base, work, result, key=None, expected=200):
    return signed(base, f"/api/developer/runner/{work['id']}/result", work['tenant'],
                  {'lease': work['lease'], 'runnerId': RUNNER, 'result': result}, expected, key)


def answer_interface(base, tenant, key=None):
    """Answers the waiting interface measurement of a shop with a clean recorded one."""
    work = claimed(base, tenant, key)
    assert work and work['kind'] == 'interface_review', work
    with urllib.request.urlopen(urllib.request.Request(base + work['data'], headers={'x-tenant': tenant}), timeout=30) as response:
        page = json.load(response)
    finish(base, work, {'digest': page['digest'], 'chromium': 'recorded', 'axe': 'recorded',
                        'pages': clean_pages([s['id'] for s in page['surfaces']], work)}, key)


def held_by(base, headers, build, role):
    """Runs one review and names the rules that stop the release."""
    answer = post(base, f"/api/developer/builds/{build['id']}/reviews", {'digest': build['digest'], 'role': role}, headers)
    found = next(r for r in answer['overview']['reviews'] if r['role'] == role)
    assert found['state'] in ('failed', 'passed', 'notApplicable'), found
    return [f['rule'] for f in found['review']['findings'] if f['blocking']]


def reviewed(base, headers, build, key=None):
    """Runs all five reviews of a build and returns their overview; every one has to let the release through."""
    path = f"/api/developer/builds/{build['id']}/reviews"
    answer = post(base, path, {'digest': build['digest']}, headers)
    assert not answer['unfinished'], answer['unfinished']
    if any(role['state'] == 'running' for role in answer['overview']['reviews']):
        answer_interface(base, headers['x-tenant'], key)
        request = urllib.request.Request(base + path, headers=headers)
        with urllib.request.urlopen(request, timeout=30) as response:
            answer = json.load(response)
    overview = answer['overview']
    held = {role['role']: (role['state'], (role['review'] or {}).get('findings'))
            for role in overview['reviews'] if role['state'] not in ('passed', 'notApplicable')}
    assert overview['releasable'] and not held, held
    return overview
