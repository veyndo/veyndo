"""How long a runner of App Studio keeps a job: as long as it reports itself alive, two minutes after its last report, and fifteen minutes when it never reports or the server does not know the report. Two real runners share the queue; their builders are recorded, so no container is started."""
import json
import os
import signal
import socketserver
import tempfile
import threading
import time
import urllib.error
import urllib.request
from contextlib import contextmanager
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

from .app_reviews import claimed, finish, signed
from .app_studio_server import runner
from .database import _execute as sql
from .hook_waiting import BUILD, STOPPED
from .runtime import artifact_path

# A runner reports every quarter of the time one report holds its job.
HELD, REPORT = 120, 30


class Builder:
    """Answers builds through a socket as the page builder does; a held one works until `release`."""

    def __init__(self, folder, name, held):
        self.socket, self.builds, self.release = f'{folder}/{name}', 0, threading.Event()
        if not held:
            self.release.set()
        builder = self

        class Handler(BaseHTTPRequestHandler):
            def log_message(self, *_):
                pass

            def address_string(self):
                return name

            def answer(self, value):
                raw = json.dumps(value).encode()
                self.send_response(200)
                self.send_header('Content-Length', str(len(raw)))
                self.end_headers()
                self.wfile.write(raw)

            def do_GET(self):
                self.answer({'status': 'ok'})

            def do_POST(self):
                self.rfile.read(int(self.headers['Content-Length'])) if self.headers['Content-Length'] else None
                builder.builds += 1
                builder.release.wait(600)
                try:
                    self.answer(STOPPED)
                except OSError:
                    pass  # The runner that asked is gone.

        class Server(socketserver.ThreadingUnixStreamServer):
            daemon_threads = True

        self.server = Server(self.socket, Handler)
        threading.Thread(target=self.server.serve_forever, daemon=True).start()

    def close(self):
        self.release.set()
        self.server.shutdown()
        self.server.server_close()


@contextmanager
def without_reports(base):
    """The server as a release without the report answers it: that call goes to an address the server does not know. Yields its address and the answers."""
    answers = []

    class Handler(BaseHTTPRequestHandler):
        def log_message(self, *_):
            pass

        def do_POST(self):
            report = self.path.endswith('/renew')
            request = urllib.request.Request(base + self.path + ('-unknown' if report else ''),
                                             data=self.rfile.read(int(self.headers['Content-Length'])),
                                             headers={k: v for k, v in self.headers.items() if k.lower() in ('content-type', 'x-tenant', 'x-glass-runner-signature')})
            try:
                with urllib.request.urlopen(request, timeout=30) as response:
                    status, raw = response.status, response.read()
            except urllib.error.HTTPError as error:
                status, raw = error.code, error.read()
            if report:
                answers.append(status)
            self.send_response(status)
            self.send_header('Content-Length', str(len(raw)))
            self.end_headers()
            self.wfile.write(raw)

    server = ThreadingHTTPServer(('127.0.0.1', 0), Handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    try:
        yield f'http://127.0.0.1:{server.server_port}', answers
    finally:
        server.shutdown()
        server.server_close()


def until(what, seconds, found):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        value = found()
        if value:
            return value
        time.sleep(0.5)
    raise AssertionError(f'{what} within {seconds} seconds')


@contextmanager
def queued(api, shop, name):
    """A hook program in the queue; the author who waits for it is told by the server how it ended."""
    def ask():
        try:
            api.call(BUILD, {'language': 'typescript', 'source': f'// {name}'}, shop['headers'])
        except (AssertionError, OSError):
            pass  # Its author stops waiting before this suite is done with the job.

    author = threading.Thread(target=ask, daemon=True)
    author.start()
    yield
    author.join(240)
    assert not author.is_alive()


def verify(api, database):
    def job(tenant):
        row = sql(database, f"""SELECT id||'|'||state||'|'||attempts||'|'||coalesce(runner_id,'')||'|'||coalesce(extract(epoch FROM lease_until-now())::int,0)
            FROM developer_jobs WHERE tenant='{tenant}' ORDER BY created_at DESC LIMIT 1""")
        if not row:
            return None
        found, state, attempts, by, left = row.split('|')
        return {'id': found, 'state': state, 'attempts': int(attempts), 'by': by, 'left': int(left)}

    def move(tenant, seconds):
        sql(database, f"UPDATE developer_jobs SET lease_until=lease_until-make_interval(secs=>{seconds}) WHERE tenant='{tenant}' AND state='running'")

    def running(tenant):
        found = job(tenant)
        return found if found and found['state'] == 'running' else None

    def said(work):
        lines = artifact_path('app-studio-runner.log').read_text().splitlines()
        return [json.loads(line)['event'] for line in lines if work in line]

    shop = api.owner('leases')
    tenant = shop['tenant']

    # A runner that never reports, as an older one does, keeps its job for fifteen minutes.
    with queued(api, shop, 'silent'):
        silent = until('a queued program', 30, lambda: claimed(api.base, tenant))
        assert 880 < job(tenant)['left'] <= 900, job(tenant)
        move(tenant, 840)
        assert claimed(api.base, tenant) is None and 0 < job(tenant)['left'] <= 60, job(tenant)
        assert finish(api.base, silent, STOPPED)['state'] == 'done'

    def report(work, expected=200, key=None, **more):
        path = f"/api/developer/runner/{work['id']}/renew"
        return signed(api.base, path, work['tenant'], {'lease': work['lease'], 'runnerId': 'recorded-fixture', **more}, expected, key)

    # The report names the lease and is signed; it brings back no job that is finished, lost or of somebody else.
    report(silent, 409)
    with queued(api, shop, 'reported'):
        work = until('a queued program', 30, lambda: claimed(api.base, tenant))
        report(work, 401, key='another-key')
        report(work, 409, lease='0' * 32)
        assert job(tenant)['left'] > 800, job(tenant)
        assert report(work) == {'leaseSeconds': HELD}
        assert HELD - 10 < job(tenant)['left'] <= HELD, job(tenant)
        move(tenant, HELD + 1)
        report(work, 409)
        again = until('the program again', 5, lambda: claimed(api.base, tenant))
        assert again['id'] == work['id'] and again['lease'] != work['lease']
        report(work, 409)
        finish(api.base, work, STOPPED, expected=409)
        finish(api.base, again, STOPPED)
    print('PASS a runner that never reports keeps its job for fifteen minutes; a report is signed, names its lease and brings back no job that was lost')

    # A server without the report: the runner asks once, keeps the job for its first lease and reports no trouble.
    with tempfile.TemporaryDirectory() as folder, without_reports(api.base) as (older, answers):
        builder = Builder(folder, 'older', held=True)
        try:
            with queued(api, shop, 'older'), runner(older, tenant, GLASS_BUILD_SOCKET=builder.socket, GLASS_QA_RUNNER_ID='newer'):
                until('the runner at work', 60, lambda: builder.builds)
                assert job(tenant)['left'] > 800, job(tenant)
                builder.release.set()
                until('its result', 20, lambda: 'hook_build' in said(job(tenant)['id']))
        finally:
            builder.close()
    assert len(answers) == 1 and said(job(tenant)['id']) == ['hook_build'], (answers, said(job(tenant)['id']))
    print('PASS a runner beside a server that does not know the report works as before and reports no trouble')

    # Two real runners: the first works slowly, the second asks for work all the time.
    with tempfile.TemporaryDirectory() as folder:
        slow, quick = Builder(folder, 'slow', held=True), Builder(folder, 'quick', held=False)
        try:
            with queued(api, shop, 'slow'), runner(api.base, tenant, GLASS_BUILD_SOCKET=slow.socket, GLASS_QA_RUNNER_ID='slow') as first:
                until('the first runner at work', 60, lambda: slow.builds)
                until('its first report', 10, lambda: running(tenant) and running(tenant)['left'] <= HELD)
                with runner(api.base, tenant, GLASS_BUILD_SOCKET=quick.socket, GLASS_QA_RUNNER_ID='quick'):
                    # Without another report the job would be free in forty seconds.
                    move(tenant, running(tenant)['left'] - REPORT - 10)
                    kept = time.monotonic() + REPORT + 25
                    while time.monotonic() < kept:
                        found = running(tenant)
                        assert found and found['attempts'] == 1 and not quick.builds, found
                        time.sleep(1)
                    assert found['left'] > REPORT + 10, found
                    os.killpg(first.pid, signal.SIGKILL)
                    killed = time.monotonic()
                    done = until('the job of the stopped runner', HELD + 20, lambda: (lambda j: j['state'] == 'done' and j)(job(tenant)))
                    waited = time.monotonic() - killed
                    assert done['by'] == 'quick' and done['attempts'] == 2 and quick.builds == 1, done
                    assert HELD - REPORT - 10 < waited, waited
        finally:
            slow.close()
            quick.close()
    print(f'PASS a slow runner that reports itself keeps its job beyond the end of its lease; the job of a killed one went to the other runner after {waited:.0f} seconds')
