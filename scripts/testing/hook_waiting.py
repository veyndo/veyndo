"""A hook program in the queue of App Studio: it waits as long as a runner works on something else, and says when none works. The suite's own runner answers, so no container is started."""
import concurrent.futures
import json
import time
import urllib.error
import urllib.request

from .app_reviews import claimed, finish

BUILD = '/api/developer/hooks/build'
# Longer than the server waits for a runner that shows no sign of work.
BUSY = 34
# What a runner measures when the program does not stop by itself; nothing was compiled, so there is no component.
STOPPED = {'driver': 'recorded', 'image': 'recorded', 'imageId': 'recorded', 'containerExitCode': 0, 'durationMs': 1,
           'toolchain': 'recorded', 'limitExceeded': 'time'}


def verify(base, shop, other):
    """`shop` and `other` are the headers of the owners of two shops."""
    def build(headers, name):
        body = {'language': 'typescript', 'source': f'// {name} of {headers["x-tenant"]}'}
        request = urllib.request.Request(base + BUILD, data=json.dumps(body).encode(), headers={'Content-Type': 'application/json', **headers})
        started = time.monotonic()
        try:
            with urllib.request.urlopen(request, timeout=180) as response:
                status, answer = response.status, json.load(response)
        except urllib.error.HTTPError as error:
            status, answer = error.code, json.load(error)
        return status, answer, time.monotonic() - started

    def work(tenant):
        for _ in range(100):
            found = claimed(base, tenant)
            if found:
                assert found['kind'] == 'hook_build', found
                return found
            time.sleep(0.1)
        raise AssertionError('no build was queued for ' + tenant)

    status, answer, waited = build(shop, 'first')
    said = answer['errors'][0]
    assert status == 503 and said['pointer'] == '/commerceHooks/program' and 'No page verifier' in said['detail'], answer
    assert 25 < waited < 60, waited
    work(shop['x-tenant'])  # The program stayed in the queue; the runner of this suite has it now and keeps it.
    with concurrent.futures.ThreadPoolExecutor(1) as pool:
        waiting = pool.submit(build, other, 'second')
        time.sleep(BUSY)
        assert not waiting.done(), waiting.result()
        mine = work(other['x-tenant'])
        finish(base, mine, STOPPED)
        status, answer, waited = waiting.result(timeout=30)
    assert status == 200 and answer['state'] == 'done' and waited > BUSY, (status, answer, waited)
    assert answer['problem']['author'] and 'time limit' in answer['problem']['detail'], answer
    return 'A hook program waits in the queue while the runner works on another one and then gets its result; without a runner its author is told so'
