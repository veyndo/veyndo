"""Operator route metrics and redacted rejection logs on the real HTTP path; synthetic values only."""
import json, os, pathlib, time, urllib.error, urllib.request

CANARY = 'observability.canary+private@example.test'


def raw(base, path, body=None, headers=None, method=None):
    request = urllib.request.Request(base + path, data=body, headers=headers or {}, method=method)
    try:
        with urllib.request.urlopen(request, timeout=30) as response:
            return response.status, response.headers, response.read().decode()
    except urllib.error.HTTPError as error:
        return error.code, error.headers, error.read().decode()


def verify(req, oh, h, other, base, check):
    # Anonymous and merchant callers never see route metrics; only a personal operator session does.
    assert raw(base, '/api/platform/metrics')[0] == 401
    req('/api/platform/metrics', headers=h(other), expected=403)
    req('/api/platform/metrics?format=prometheus', headers=h(other), expected=403)
    # A typed JSON body receiving a string: the framework rejection text quotes the submitted value.
    status, _, body = raw(base, '/api/auth/login', json.dumps(CANARY).encode(),
                          {'Content-Type': 'application/json'}, 'POST')
    assert status in (400, 422) and CANARY in body, (status, body)
    metrics = req('/api/platform/metrics', headers=oh)
    login = next(r for r in metrics['routes'] if r['route'] == '/api/auth/login' and r['method'] == 'POST')
    assert login['count'] >= 1 and login['status']['4xx'] >= 1
    assert sum(login['buckets']) == login['count'] and len(login['buckets']) == len(metrics['bucketsMs']) + 1
    assert 0 <= login['latency']['p50Ms'] <= login['latency']['p99Ms'] <= login['latency']['maxMs'] + 0.01
    shops = next(r for r in metrics['routes'] if r['route'] == '/api/platform/shops/{id}' and r['method'] == 'GET')
    assert shops['dbTransactions'] >= shops['count'] and shops['responseBytes'] > 0, shops
    text = json.dumps(metrics)
    assert CANARY not in text and other['workspace'] not in text, 'metrics name templates, never tenants or values'
    status, headers, prometheus = raw(base, '/api/platform/metrics?format=prometheus', headers={
        k: v for k, v in oh.items() if k.lower() == 'authorization'})
    assert status == 200 and headers['content-type'].startswith('text/plain; version=0.0.4')
    assert 'veyndo_http_request_duration_seconds_bucket{method="POST",route="/api/auth/login",le="+Inf"}' in prometheus
    assert 'veyndo_http_rejection_lines_suppressed_total' in prometheus
    check('operator route metrics: templates, status classes, latency histogram, bytes and DB transactions; anonymous 401, merchant 403')
    log = pathlib.Path(os.environ.get('TEST_SERVER_LOG', pathlib.Path(__file__).resolve().parents[1] / 'artifacts/integration-server.log'))
    for _ in range(20):
        lines = [l for l in log.read_text().splitlines() if l.startswith('http_rejection') and 'route=/api/auth/login ' in l]
        if lines:
            break
        time.sleep(0.1)
    assert lines and 'kind=' in lines[-1] and ('status=422' in lines[-1] or 'status=400' in lines[-1]), lines
    assert CANARY not in log.read_text() and 'observability.canary' not in log.read_text()
    check('client-error log line names route, kind and status while the submitted e-mail value never reaches the log')
